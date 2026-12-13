---
title: Releasing
nav_order: 11
---

# Releasing

vinoAuthFace uses sequential integer version tags (`v2`, `v3`, `v4`, ...).

```bash
scripts/release.sh --dry-run   # preview next tag and merged PRs
scripts/release.sh             # tag origin/main HEAD and push
```

Pushing a tag triggers `.github/workflows/release.yml`, which builds the musl, OpenVINO, and settings binaries with `VINOAUTHFACE_VERSION` set to the tag (local builds report `dev`), builds `.deb`/`.rpm` packages, and publishes a GitHub Release with the packages, `vinoauthface-binaries-x86_64.tar.xz` (every binary, one archive), `vinoauthface-source.tar.gz`, `install.sh`, and `SHA256SUMS`.
