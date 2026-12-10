# Security policy

## Supported versions

tafukt is pre-1.0. Only the latest release gets security fixes.

## Reporting a vulnerability

**Please don't open a public issue.** Report it privately through
[GitHub's private vulnerability reporting](https://github.com/ayem1412/tafukt/security/advisories/new).

Include what you found, how to reproduce it, and the impact you expect. You'll get a reply within a
week. Once a fix is released, you'll be credited in the advisory unless you'd rather not be.

## Scope

tafukt talks to untrusted peers, trackers and DHT nodes, so these are especially relevant:

- crashes, panics or memory corruption caused by malformed bencode, peer messages, tracker or DHT responses
- resource exhaustion (memory, disk, file descriptors) that a remote peer can trigger
- path traversal: torrent metadata writing files outside the download directory
- unauthenticated access to the gRPC API when it's bound to a non-local address
