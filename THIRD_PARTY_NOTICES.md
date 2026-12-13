# Licensing boundaries

The upstream Duck ToolBox management code incorporated here remains under the root MIT
license. The Play Integrity engine is a separate program distributed in the same
installation archive and a regular embedded source directory, without a Git submodule.
Its native library is loaded by Zygisk into selected Android
processes; it is not linked into the `skyd` management executable. Management uses
the documented engine CLI and configuration formats.

All code derived from Play Integrity Fork, including translated or adapted code,
is kept in the `components/play-integrity` source component under GPLv3,
except dependencies with their own notices. See its LICENSE, NOTICE and UPSTREAM.json.
The root MIT license does not replace those terms.

Binary distributions include engine licenses, dependency notices, build metadata
and source revision identifiers. The Play Integrity and Device Faker source links
point to the exact build commit in this repository. Build scripts and lockfiles
record the dependency versions used by that commit.

The composite Zygisk library statically links the Play Integrity and Device Faker
engines and the callback dispatcher. This combined library is distributed under
GPL-3.0-only; original dependency licenses and copyright notices still apply.
The `skyd` executable communicates with the separate management processes and does
not link either GPL engine. The root MIT license does not replace component terms.

The language spoofing component in `components/language-spoof` also joins the GPL
composite library. It statically links the pinned LSPlant and DexBuilder sources
under LGPL-3.0 and parallel-hashmap under Apache-2.0. A small MIT-licensed adaptation
of the existing xDL symbol lookup supplies ART prefix resolution. Original notices
and licenses accompany the combined library. Source revisions and retrieval
instructions are recorded in the component's NOTICE and README. The MIT
management crates do not link this component.

Existing third-party notices, including `module/licenses/rkp-v1-oracle.txt`, remain
applicable to their respective components.

Kernel module ELF inspection links the `object` crate (version locked in `Cargo.lock`)
with only its ELF reader enabled in production. It is used under its MIT license;
the copyright and license are included in `module/licenses/object-MIT.txt`.

TrustKernel provisioning loads the device's existing `libkphproxy.so` at runtime in
an isolated worker. No KPH vendor executable or library is distributed by this module.
The root MIT license covers the independently written adapter, not the device's vendor
libraries. Vendor ABI and firmware compatibility still require device validation.

Linux environment import uses `tar` 0.4.46 and `filetime` 0.2.29 under their MIT
licenses, included in `module/licenses/tar-MIT.txt` and `filetime-MIT.txt`.
Gzip decoding uses the existing locked `flate2` / `zlib-rs` backend.
The separate static ARM64 Tini executable is pinned to upstream v0.19.0 and its
SHA-256 in `components/linux-env/tini.json`; its original copyright and MIT license
are included in `module/licenses/tini-MIT.txt`. It is copied into each environment's
private runtime mount and is not linked into `skyd`.

Device Faker source is embedded under `components/device-faker/engine`, derived
from Seyud/device_faker at the revision in `UPSTREAM_REVISION`. It is a normal
source directory, without a Git submodule or separate root-manager module. The
original GPL license, NOTICES and copyrights are retained. Adaptations, the
management CLI and density helper use GPL-3.0-or-later. The composite
dispatcher uses GPL-3.0-only, matching the linked PI engine.
See [the component documentation](components/device-faker/README.md).

Device Faker links `prop-rs` and `prop-rs-android` from KernelSU2/ksu_props at
`ddb6ee7294467f7f25bad2118e9e24eee104144b`. That revision has no license text or
package license declaration. The component GPL notices do not replace dependency
license terms.


## TEESimulator

[TEESimulator](https://github.com/JingMatrix/TEESimulator) by JingMatrix is embedded
under `components/teesimulator` and staged into `module/teesimulator`. Its original
`LICENSE` and `NOTICE` files are retained in `components/teesimulator` and copied into
`module/licenses/teesimulator`.

## HMA-OSS

[HMA-OSS](https://github.com/frknkrc44/HMA-OSS) by frknkrc44 is staged as a companion
Zygisk module in `module/hma-oss` from the pinned upstream release
(`components/hma-oss/release.json`). Its source is retained under `components/hma-oss`;
`LICENSE.md` (GPLv3) and `CREDITS.md` are copied into `module/licenses/hma-oss`.

## ZygiskNext

[ZygiskNext](https://github.com/Dr-TSNG/ZygiskNext) (5ec1cff, Dr-TSNG/Nullptr, Aviraxp,
LSPosed Developers) is fetched from its pinned GitHub release (`components/zygisk-next/release.json`)
and staged as a companion module in `module/zygisk-next`. Its `README.md` is copied into
`module/licenses/zygisk-next`.

## zygisk-detach

[zygisk-detach](https://github.com/j-hc/zygisk-detach) by j-hc (Apache-2.0) is fetched
from its pinned GitHub release (`components/zygisk-detach/release.json`, SHA-256 verified
at staging time) and installed verbatim as a companion module in `module/zygisk-detach`.
Its `LICENSE` is copied into `module/licenses/zygisk-detach`.
