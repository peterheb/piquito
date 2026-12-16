/* Security-scoped bookmarks, for the Mac App Store's copy. Its sandbox
 * lets the app read a file the user chose, by the Open panel or a drop,
 * until the app quits; a bookmark made then is what lets it read the same
 * file on a later day (Apple's App Sandbox guide, "Security-Scoped
 * Bookmarks and Persistent Resource Access"; the entitlement
 * com.apple.security.files.bookmarks.app-scope, scripts/mas.entitlements).
 * Outside a sandbox nothing calls these (scoped.rs). */
#import <Foundation/Foundation.h>
#include <stdlib.h>
#include <string.h>

/* A bookmark of the file at path, to read it and no more: malloc'd, *n
 * bytes, the caller's to free. NULL when macOS makes none. */
unsigned char *pkapp_bookmark(const char *path, size_t *n) {
    @autoreleasepool {
        NSURL *url = [NSURL fileURLWithPath:@(path)];
        NSData *d = [url bookmarkDataWithOptions:NSURLBookmarkCreationWithSecurityScope |
                                                 NSURLBookmarkCreationSecurityScopeAllowOnlyReadAccess
                  includingResourceValuesForKeys:nil
                                   relativeToURL:nil
                                           error:NULL];
        unsigned char *out = d.length ? malloc(d.length) : NULL;
        if (!out)
            return NULL;
        memcpy(out, d.bytes, d.length);
        *n = d.length;
        return out;
    }
}

/* The file a bookmark names, readable from here until the app quits: its
 * path now, which is a new one if the file was moved, in out. 0, or 1 when
 * macOS calls the bookmark stale and wants a new one made; -1 when the
 * file is gone or the bookmark is not this app's. */
int pkapp_bookmark_open(const unsigned char *b, size_t n, char *out, size_t outlen) {
    @autoreleasepool {
        BOOL stale = NO;
        NSURL *url = [NSURL URLByResolvingBookmarkData:[NSData dataWithBytes:b length:n]
                                               options:NSURLBookmarkResolutionWithSecurityScope |
                                                       NSURLBookmarkResolutionWithoutUI
                                         relativeToURL:nil
                                   bookmarkDataIsStale:&stale
                                                 error:NULL];
        const char *path = url.fileSystemRepresentation;
        if (!path || strlen(path) >= outlen || ![url startAccessingSecurityScopedResource])
            return -1;
        strcpy(out, path);
        return stale ? 1 : 0;
    }
}
