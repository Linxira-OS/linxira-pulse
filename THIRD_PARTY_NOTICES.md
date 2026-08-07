# Third-Party Notices

No third-party source code or binary assets have been imported into Linxira
Pulse at this stage. Cargo dependencies retain their upstream licenses and will
be inventoried before the first distribution.

When migrating legacy code or adding an asset, record:

- component and local path;
- upstream project and immutable version or commit;
- copyright holder;
- license and required notices;
- whether the component was modified;
- redistribution restrictions for binary assets.

Live2D Cubism components, Live2D models, VRM/VRMA assets, fonts and vendored web
libraries require individual review and are not covered by the project AGPL
merely because they appear in the same distribution.

## First-party creative assets

`Lumi.vrm` is recorded as a first-party companion candidate owned by
`BoHuYeShan`; see `assets/companions/lumi/ASSET.md`. It was generated with VRoid
Studio 2.4.1. The current external binary is not in this repository because its
embedded VRM permissions still prohibit commercial use and redistribution.

## Runtime libraries

- `keyring` 4.1.5, MIT OR Apache-2.0: cross-platform credential access. Pulse
  uses Windows Credential Manager through `windows-native-keyring-store` and
  Linux Secret Service through `zbus-secret-service-keyring-store`.
