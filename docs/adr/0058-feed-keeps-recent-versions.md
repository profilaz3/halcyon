# ADR 0058: The APT feed keeps recent versions only

## Context

The APT feed kept every version since 0.2.5. After 0.9.5 it holds 894 MB, with
a limit of 900 MB and GitHub Pages' own maximum at 1 GB. The next release adds
about 54 MB and no longer fits.

APT offers the newest version and reads no older package to get there. Older
ones serve a person who chooses a version by hand. Every one of them is also an
asset of its GitHub release, with its checksum and corresponding source.

## Decision

`scripts/apt/distribution.json` names the oldest app version the feed offers in
`oldest_kept`, now 0.8.0. Preparing a new generation leaves out the app and
Islands packages before it. Everything else stays: newer packages, the two
enrollment packages, every release's review files and all by-hash indexes.

The value is part of the reviewed file whose SHA256 the protected signing job
requires, so only a reviewed change can remove a version. The check before
signing derives the same list from the signed previous inventory. It refuses a
generation that lacks any other published file, and one that still offers a
version before `oldest_kept`. A pinned release can never be older than it, so
raising the value also takes the older releases out of the pinned list. Their
review files stay in the feed from the generations that carried them.

## Alternatives

- **A limit of 950 MB** fits this release only and leaves nothing below GitHub's
  maximum.
- **Another host** needs a new address in every installed update source.
- **Removing old versions automatically by size** would drop packages nobody
  reviewed.

## Consequences

The feed starts again at about 260 MB before 0.9.7, room for about ten releases.
`apt install cosmic-ext-halcyon=<version>` works for 0.8.0 and later. Earlier
versions are downloaded from their GitHub release. The first generation after
this change still reads the whole previous feed once.
