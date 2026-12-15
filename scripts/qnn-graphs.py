#!/usr/bin/env python3
"""The NPU's graphs in DIR held to the catalog (libpiquito's models.json, the
vendored copy's QNN editions) before they go to models.piquito.net: each
file's size and SHA-256 the catalog's, and its header as libpiquito's npu/qnn.c
writes it (little-endian: PK_QNN_GRAPH's, 616 bytes, for a Parakeet, and
PK_QNN_COHERE_GRAPH's, 704 bytes, for a Cohere Transcribe 2) saying what the
catalog says the file is - the chip it lists the graph under, and the model:
the key the engine makes from the slim file the app downloads with the graph
(in DIR too, and held to the catalog as well), its checkpoint and
conversion, the whole length (3072 feature frames, PK_QNN_FRAMES) and every
layer - and every input and output the shape of the engine's buffer for it,
as the engine's own check (check_head) would take the file. A phone whose
chip has a graph downloads it without trying it first, so a file under the
wrong chip or model is a model that fails there for everyone.

    scripts/qnn-graphs.py DIR
"""

import hashlib
import json
import os
import re
import struct
import sys

here = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
QNN_C = os.path.join(here, "vendor", "piquito", "npu", "qnn.c")
with open(QNN_C, encoding="utf-8") as f:
    qnn_c = f.read()


def engine(pattern):
    """the one group of pattern in the vendored engine's qnn.c, whose
    defines are aligned in columns: a pattern spells their space \\s+"""
    m = re.search(pattern, qnn_c)
    if not m:
        sys.exit(f"{QNN_C} has no {pattern}: not the engine this script reads")
    return m.group(1)


FRAMES = int(engine(r"#define PK_QNN_FRAMES\s+(\d+)"))  # the length it asks for

# Each family's graph file, by the architecture its slim file names
# (core/pkf.h): the magic the engine reads, the header's layout, and the
# header's size as qnn.c asserts it "as tools read it", which a change of
# layout changes. A header is the magic, key, chip, made and built; for
# Cohere then its outputs, 1 or 3 with the alignment's two taps, and a
# zero; then the inputs' and outputs' names, ids, ranks and dims (6 of
# each, Cohere's 8 whatever its outputs), and the bytes of the QNN binary
# that follows. The magics keep the project's old name, which the
# published graphs carry.
GRAPHS = {
    "parakeet-tdt": (
        engine(r'#define PK_QNN_GRAPH\s+"([^"]+)"'),
        struct.Struct("<32s176s32s64s64s96s6I6I24IQ"),
        int(engine(r"sizeof\(cache_head\) == (\d+)")),
    ),
    "cohere-asr": (
        engine(r'#define PK_QNN_COHERE_GRAPH\s+"([^"]+)"'),
        struct.Struct("<32s176s32s64s64s2I128s8I8I32IQ"),
        int(engine(r"sizeof\(cohere_cache_head\) == (\d+)")),
    ),
}


def catalog():
    """each model's name, its slim file and its graphs, as (chip, file, bytes,
    sha256): the QNN editions of the vendored models.json, which the app
    offers (build.rs)"""
    with open(
        os.path.join(here, "vendor", "piquito", "models.json"), encoding="utf-8"
    ) as f:
        models = json.load(f)["models"]
    out = []
    for m in models:
        qnn = [ed for ed in m["editions"] if ed["runtime"]["kind"] == "qnn"]
        if qnn:
            s = qnn[0]["model"]
            graphs = [
                (
                    ed["runtime"]["chip"],
                    ed["encoder"]["file"],
                    ed["encoder"]["bytes"],
                    ed["encoder"]["sha256"],
                )
                for ed in qnn
            ]
            out.append((m["name"], (s["file"], s["bytes"], s["sha256"]), graphs))
    return out


def text(b):
    """a NUL-padded field"""
    return b.split(b"\0", 1)[0].decode("utf-8", "replace")


def field(s, n):
    """s as the engine writes it into a zeroed field of n bytes (snprintf),
    which it compares with all n of a file's (memcmp)"""
    return s.encode()[: n - 1].ljust(n, b"\0")


def padded(b):
    """whether b is a string and zeros after it, as the engine writes each
    of a header's (qnn.c's padded)"""
    z = b.find(b"\0")
    return z >= 0 and not any(b[z:])


def held(path, size, sha256):
    """why the file at path isn't the catalog's, or None"""
    if not os.path.exists(path):
        return "not in DIR"
    n = os.path.getsize(path)
    if n != size:
        return f"{n} bytes, the catalog's {size}"
    h = hashlib.sha256()
    with open(path, "rb") as f:
        while b := f.read(1 << 24):
            h.update(b)
    return (
        None
        if h.hexdigest() == sha256
        else f"SHA-256 {h.hexdigest()}, not the catalog's"
    )


def pkf(path):
    """what of a .pkf the engine's graph check reads (libpiquito's
    core/pkf.h): its architecture, params, metadata, tensors' names, and
    the SHA-256 of its data the header keeps"""
    with open(path, "rb") as f:
        b = f.read(256)
        n_params, n_tensors, params_off, tensors_off = struct.unpack_from(
            "<IIQQ", b, 104
        )
        meta_off, meta_size = struct.unpack_from("<QQ", b, 144)
        f.seek(params_off)
        p = f.read(40 * n_params)
        f.seek(tensors_off)
        t = f.read(96 * n_tensors)
        f.seek(meta_off)
        m = f.read(meta_size).split(b"\0")
    params = {}
    for i in range(n_params):
        key, kind, v = struct.unpack_from("<32sI4s", p, 40 * i)
        params[text(key)] = struct.unpack(
            "<f" if kind == 2 else "<i" if kind == 1 else "<I", v
        )[0]
    return {
        "arch": text(b[8:40]),
        "params": params,
        "meta": {k.decode(): v.decode() for k, v in zip(m[0::2], m[1::2])},
        "tensors": {text(t[96 * i : 96 * i + 48]) for i in range(n_tensors)},
        "digest": b[176:208].hex(),
    }


def key(model):
    """the key the engine makes for the slim file's model (qnn.c's
    cache_key): the checkpoint and conversion its metadata names, which a
    slim file has as the full file does - in a file without them its own
    data's SHA-256 - then the length and the layers"""
    meta, layers = model["meta"], model["params"]["n_layers"]
    if "source_sha256" in meta and "converter" in meta:
        return f"{meta['source_sha256']} {meta['converter']} {FRAMES} {layers}"
    return f"{model['digest']} {FRAMES} {layers}"


def shapes(model):
    """the shape of the engine's buffer for each input and output of the
    slim file's graph (qnn.c's io_shape): the features, the subsampling's
    two masks, the convolution module's, the keys' bias, then the encoding,
    and for a Cohere with the alignment's heads (a slim file with
    align.piece) the outputs of the two layers those read, each the
    encoding's shape"""
    p = model["params"]
    t1 = (FRAMES + 1) // 2  # the encoder's three halvings of the length
    t2 = (t1 + 1) // 2
    t3 = (t2 + 1) // 2
    ins = [[1, FRAMES, p["n_mels"], 1], [1, t1, 1, 1], [1, t2, 1, 1], [t3, 1]]
    taps = model["arch"] == "cohere-asr" and "align.piece" in model["tensors"]
    return ins + [[1, 1, t3]] + [[t3, p["d_model"]]] * (3 if taps else 1)


def graph(path, chip, model):
    """why the graph at path isn't what the catalog lists it as (None where
    it is), and what made it"""
    magic, head, _ = GRAPHS[model["arch"]]
    size = os.path.getsize(path)
    with open(path, "rb") as f:
        b = f.read(head.size)
    if len(b) < head.size:
        return f"{size} bytes, short of a {magic} header", None
    h = head.unpack(b)
    if model["arch"] == "cohere-asr":
        n_out, pad = h[5:7]
        h = h[:5] + h[7:]
    else:
        n_out, pad = 1, 0
    got_magic, got_key, got_chip, made, built, names = h[:6]
    n = len(names) // 16  # the header's slots for inputs and outputs
    ids, rank, dims = h[6 : 6 + n], h[6 + n : 6 + 2 * n], h[6 + 2 * n : -1]
    nbytes = h[-1]
    makers = f"{text(made)}, QNN {text(built)}"
    want_key, want = key(model), shapes(model)
    if got_magic != field(magic, 32):
        return f"not {magic}: {text(got_magic)!r}", None
    if not all(padded(s) for s in (got_chip, made, built)):
        return "a header whose chip, made or built is not padded with zeros", None
    if text(got_chip) != chip:
        return f"compiled for the chip {text(got_chip)}, listed under {chip}", makers
    if got_key != field(want_key, 176):
        return (
            f"the graph of {text(got_key)!r}, where the slim file's is {want_key!r}",
            makers,
        )
    if pad:
        return f"{pad} in its header where the engine writes a 0", makers
    if n_out != len(want) - 5:
        outs = f"{n_out} encoder output" + "s" * (n_out != 1)
        return f"{outs}, where the slim file's model reads {len(want) - 5}", makers
    for i, w in enumerate(want):
        name = names[16 * i : 16 * i + 16]
        twice = any(
            ids[j] == ids[i] or names[16 * j : 16 * j + 16] == name for j in range(i)
        )
        if not name[0] or not padded(name) or twice:
            return f"its input or output {i} with no name and id of its own", makers
        # the rank and all four dims, as the engine compares them: a shape
        # cut to the rank would hide a wrong rank, or a dim past it
        d, full = list(dims[4 * i : 4 * i + 4]), w + [0] * (4 - len(w))
        if rank[i] != len(w) or d != full:
            role = "input" if i < 5 else "output"
            return (
                f"its {role} {text(name)} of rank {rank[i]}, {d}, "
                f"the engine's {len(w)}, {full}",
                makers,
            )
    # the engine reads a binary of under 4 GiB, the rest of the file
    if not 0 < nbytes < 1 << 32 or nbytes != size - head.size:
        return f"a binary of {nbytes} bytes in {size - head.size}", makers
    return None, makers


def main():
    if len(sys.argv) != 2:
        sys.exit("usage: " + __doc__.strip().splitlines()[-1].strip())
    for magic, head, size in GRAPHS.values():
        if head.size != size:
            sys.exit(f"{magic}'s header is {size} bytes in {QNN_C}, {head.size} here")
    d = sys.argv[1]
    bad = 0
    for name, (slim, size, sha), graphs in catalog():
        why = held(os.path.join(d, slim), size, sha)
        if not why:
            model = pkf(os.path.join(d, slim))
            if model["arch"] not in GRAPHS:
                why = f"a {model['arch']} model, which has no graph"
        print(f"{slim}: {why}" if why else f"{slim}: the catalog's")
        if why:
            bad += 1 + len(graphs)
            continue
        for chip, file, size, sha in graphs:
            path = os.path.join(d, file)
            why, makers = held(path, size, sha), None
            if not why:
                why, makers = graph(path, chip, model)
            said = why or f"the catalog's, {name} for {chip}"
            print(f"{file}: {said}" + (f" ({makers})" if makers else ""))
            bad += why is not None
    if bad:
        sys.exit(f"{bad} of the files not what the catalog says")


if __name__ == "__main__":
    main()
