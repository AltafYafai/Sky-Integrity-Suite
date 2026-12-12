# Sky Integrity Suite

**Sky Integrity Suite** is a focused Android root module (KernelSU, APatch, or Magisk) built on [Duck ToolBox](https://github.com/eltavine/Duck-ToolBox) that brings together keystore attestation spoofing, Play Integrity fixes, ZRAM & swap management, app-list hiding, and standalone Zygisk runtime support.

## Included Features & Components

- **Tricky Store & TEESimulator Manager**: Full WebUI management for Tricky Store, OhMyKeymint, and the bundled [TEESimulator](https://github.com/JingMatrix/TEESimulator) engine (`components/teesimulator`), including keybox validation/import, target list management, and security patch policy configuration.
- **Play Integrity**: Embedded GPLv3 Play Integrity engine (`components/play-integrity`) with WebUI fingerprint configuration, migration, and diagnostics.
- **ZRAM & Swap**: ZRAM disk sizing, compression algorithm selection, swappiness/memory tuning, and opt-in boot profiles (`crates/sky-zram`).
- **HMA-OSS**: Bundled [HMA-OSS](https://github.com/frknkrc44/HMA-OSS) Zygisk module (`components/hma-oss`, staged from the pinned `oss-179` release) for hiding installed app lists and package queries, managed from this WebUI (status, per-app rules, templates, settings, logs) instead of the separate manager app.
- **ZygiskNext**: Bundled [ZygiskNext](https://github.com/Dr-TSNG/ZygiskNext) standalone Zygisk implementation (`components/zygisk-next`, pinned to `v1.5.3`), with provider and bundled-module status on the Zygisk page.

## Credits & Authors

- **Repository Maintainer**: [AltafYafai](https://github.com/AltafYafai)
- **Duck ToolBox (Upstream Base)**: [Eltavine](https://github.com/eltavine), [KOW](https://github.com/KOWX712), [MhmRdd](https://github.com/MhmRdd) — [eltavine/Duck-ToolBox](https://github.com/eltavine/Duck-ToolBox)
- **TEESimulator**: [JingMatrix](https://github.com/JingMatrix) — [JingMatrix/TEESimulator](https://github.com/JingMatrix/TEESimulator)
- **HMA-OSS**: [frknkrc44](https://github.com/frknkrc44) — [frknkrc44/HMA-OSS](https://github.com/frknkrc44/HMA-OSS)
- **ZygiskNext**: [5ec1cff](https://github.com/5ec1cff), [Nullptr (Dr-TSNG)](https://github.com/Dr-TSNG), [Aviraxp](https://github.com/aviraxp), and [LSPosed Developers](https://github.com/LSPosed) — [Dr-TSNG/ZygiskNext](https://github.com/Dr-TSNG/ZygiskNext)
- **Tricky Addon**: [KOWX712](https://github.com/KOWX712/Tricky-Addon-Update-Target-List)

## Licensing

Management code derived from Duck ToolBox remains under the root [MIT License](LICENSE). Bundled components retain their respective licenses and copyright notices; see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) and `module/licenses/`.
