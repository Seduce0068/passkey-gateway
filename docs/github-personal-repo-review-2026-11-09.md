# 個人GitHubリポジトリ レビュー（2026-11-09 03:17）

- 対象: **24リポジトリ**（onoderakeita所有）
- public: 5件 / private: 19件
- fork: 4件 / archived: 0件

## 1. P0 セキュリティ（要確認）

- なし

## 2. P1 品質・衛生

- **onoderakeita/grobalOpencodeSettings**: lockfileなし
- **onoderakeita/dsh-config**: lockfileなし
- **onoderakeita/KubuntuStrageCleanRustscript**: CIなし
- **onoderakeita/Policy_discussion_casualconversation**: CIなし / lockfileなし
- **onoderakeita/knowledge**: READMEなし / lockfileなし
- **onoderakeita/openclaw-workspace**: READMEなし
- **onoderakeita/howdy-notifier**: READMEなし / CIなし
- **onoderakeita/userscript**: CIなし / lockfileなし
- **onoderakeita/system_all_update**: CIなし
- **onoderakeita/workflows**: publicでブランチ保護なし
- **onoderakeita/-----onetab---**: READMEなし
- **onoderakeita/Pixiv_Ultimate_Filter**: READMEなし / CIなし / lockfileなし
- **onoderakeita/X-Twitter-Search-and-Timeline-Mute**: READMEなし / CIなし / lockfileなし
- **onoderakeita/pixivAndroidtool**: READMEなし
- **onoderakeita/kaibunshoHokanko**: READMEなし / CIなし

## 3. P2 ドキュメント・鮮度

- 長期更新なし（180日超）: onoderakeita/-----onetab---（324日前）, onoderakeita/Pixiv_Ultimate_Filter（336日前）,
  onoderakeita/X-Twitter-Search-and-Timeline-Mute（350日前）, onoderakeita/pixivAndroidtool（451日前）,
  onoderakeita/kaibunshoHokanko（1266日前）
- description未設定: onoderakeita/jarvis, onoderakeita/KubuntuStrageCleanRustscript, onoderakeita/userscript,
  onoderakeita/system_all_update, onoderakeita/openIllustration, onoderakeita/-rustscript, onoderakeita/-----onetab---,
  onoderakeita/pixivAndroidtool, onoderakeita/kaibunshoHokanko
- LICENSEなし（private含む）: onoderakeita/grobalOpencodeSettings, onoderakeita/dsh-config,
  onoderakeita/KubuntuStrageCleanRustscript, onoderakeita/Policy_discussion_casualconversation, onoderakeita/knowledge,
  onoderakeita/openclaw-workspace, onoderakeita/system-diagnostics, onoderakeita/howdy-notifier,
  onoderakeita/userscript, onoderakeita/system_all_update, onoderakeita/workflows, onoderakeita/-rustscript,
  onoderakeita/-----onetab---, onoderakeita/Pixiv_Ultimate_Filter, onoderakeita/X-Twitter-Search-and-Timeline-Mute,
  onoderakeita/pixivAndroidtool, onoderakeita/kaibunshoHokanko

## 3.2 publicリポジトリのリスク

| リポジトリ | fork | サイズ | secretアラート | ブランチ保護 | 備考 |
|---|---|---|---|---|---|
| onoderakeita/OpenCodeRust | fork | 1446KB | 0 | none | 上流: ChrisFeldmeier/OpenCodeRust |
| onoderakeita/UserScripts | fork | 31695KB | 0 | none | 上流: hoothin/UserScripts |
| onoderakeita/ZenzaWatch | fork | 9261KB | 0 | none | 上流: kphrx/ZenzaWatch |
| onoderakeita/opencode | fork | 615657KB | 6 | none | 上流: anomalyco/opencode / 大容量fork |
| onoderakeita/workflows | - | 11KB | - | none | - |

- public forkは上流コードをそのまま公開するため、上流のシークレットスキャン検知が引き継がれる（実害は上流判断）
- 所有リポジトリ（例: workflows）はブランチ保護とActions権限の見直しを推奨

## 1.1 情報: fork由来の検知（対応は上流判断）

- onoderakeita/opencode ← anomalyco/opencode: secret-scanning 6件（alibaba_cloud_access_key_secret）（上流コード。テスト用フィクスチャの可能性）

## 3.1 forkの状態（上流由来）

- onoderakeita/opencode ← anomalyco/opencode（default: dev, 最終push 2026-10-31, local: repos/onoderakeita/opencode）
- onoderakeita/OpenCodeRust ← ChrisFeldmeier/OpenCodeRust（default: master, 最終push 2026-11-08, local:
  ドキュメント/作業用/opencode_opencoderust/opencoderust/OpenCodeRust）
- onoderakeita/UserScripts ← hoothin/UserScripts（default: master, 最終push 2026-10-28, local: ドキュメント/作業用/UserScripts）
- onoderakeita/ZenzaWatch ← kphrx/ZenzaWatch（default: playlist-deploy, 最終push 2026-10-28, local: ドキュメント/作業用/ZenzaWatch）

## 4. リポジトリ別一覧

| リポジトリ | 公開 | fork | 最終push | サイズ | README | LICENSE | CI | テスト | local | 状態 |
|---|---|---|---|---|---|---|---|---|---|---|
| onoderakeita/-----onetab--- | private |  | 2025-12-20 | 0KB | ✗ | ✗ | 0 | 0 | ✓ | ok |
| onoderakeita/-rustscript | private |  | 2026-09-22 | 0KB | ✓ | ✗ | 0 | 0 | ✓ | ok |
| onoderakeita/KubuntuStrageCleanRustscript | private |  | 2026-11-08 | 721KB | ✓ | ✗ | 0 | 0 | ✓ | ok |
| onoderakeita/OpenCodeRust | **public** | fork | 2026-11-08 | 1446KB | ✓ | ✓ | 1 | 6 | ✓ | ok |
| onoderakeita/Pixiv_Ultimate_Filter | private |  | 2025-12-08 | 10KB | ✗ | ✗ | 0 | 0 | ✓ | ok |
| onoderakeita/Policy_discussion_casualconversation | private |  | 2026-11-08 | 247KB | ✓ | ✗ | 0 | 0 | ✓ | ok |
| onoderakeita/UserScripts | **public** | fork | 2026-10-28 | 31695KB | ✓ | ✗ | 5 | 0 | ✓ | ok |
| onoderakeita/X-Twitter-Search-and-Timeline-Mute | private |  | 2025-11-24 | 7KB | ✗ | ✗ | 0 | 0 | ✓ | ok |
| onoderakeita/ZenzaWatch | **public** | fork | 2026-10-28 | 9261KB | ✓ | ✗ | 0 | 15 | ✓ | ok |
| onoderakeita/dsh-config | private |  | 2026-11-08 | 180KB | ✓ | ✗ | 1 | 0 | - | ok |
| onoderakeita/grobalOpencodeSettings | private |  | 2026-11-08 | 524KB | ✓ | ✗ | 1 | 14 | ✓ | ok |
| onoderakeita/howdy-notifier | private |  | 2026-11-08 | 2KB | ✗ | ✗ | 0 | 0 | ✓ | ok |
| onoderakeita/jarvis | private |  | 2026-11-08 | 422KB | ✓ | ✓ | 1 | 1 | ✓ | ok |
| onoderakeita/kaibunshoHokanko | private |  | 2023-05-23 | 68KB | ✗ | ✗ | 0 | 1 | ✓ | ok |
| onoderakeita/knowledge | private |  | 2026-11-08 | 17KB | ✗ | ✗ | 1 | 0 | ✓ | ok |
| onoderakeita/openIllustration | private |  | 2026-11-03 | 9910KB | ✓ | ✓ | 1 | 6 | ✓ | ok |
| onoderakeita/openclaw-workspace | private |  | 2026-11-08 | 8KB | ✗ | ✗ | 0 | 0 | ✓ | ok |
| onoderakeita/opencode | **public** | fork | 2026-10-31 | 615657KB | ✓ | ✓ | 22 | 1790 | ✓ | risky-wf |
| onoderakeita/openrustbooks | private |  | 2026-11-02 | 528KB | ✓ | ✓ | 1 | 0 | ✓ | ok |
| onoderakeita/pixivAndroidtool | private |  | 2025-08-15 | 0KB | ✗ | ✗ | 0 | 0 | ✓ | ok |
| onoderakeita/system-diagnostics | private |  | 2026-11-08 | 123KB | ✓ | ✗ | 1 | 1 | ✓ | ok |
| onoderakeita/system_all_update | private |  | 2026-11-08 | 33KB | ✓ | ✗ | 0 | 0 | ✓ | ok |
| onoderakeita/userscript | private |  | 2026-11-08 | 264KB | ✓ | ✗ | 0 | 0 | ✓ | ok |
| onoderakeita/workflows | **public** |  | 2026-11-02 | 11KB | ✓ | ✗ | 2 | 0 | ✓ | ok |

## 5. 注記

- secret-scanning / dependabot アラートAPIはトークン権限により `None`（未取得）の場合がある
- `risky-wf` はGitHub Actionsの静的パターン検出（誤検知を含む）
- ローカルcloneの状態はreview時点
