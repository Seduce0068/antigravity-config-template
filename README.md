# antigravity-config-template

Antigravity CLI（`agy`）および Gemini CLI の設定ファイルを、秘密情報を除去した
Tier 0 公開テンプレートとして管理するリポジトリです。

## 構成と導線

| パス | 内容 | 入口 |
| --- | --- | --- |
| `AGENTS.md` | リポジトリ固有のエージェント指示・Tier 0 境界・検証手順 | [AGENTS.md](AGENTS.md) |
| `sanitized/` | サニタイズ済み設定スナップショット群（JSON） | `sanitized/antigravity-cli-settings.json` |
| `rules/` | 参照用ルールファイル（`AGENTS.reference.md` / `GEMINI.md`） | [rules/AGENTS.reference.md](rules/AGENTS.reference.md) |
| `bin/` | サニタイズ済み設定のエクスポート補助スクリプト（Rust） | `bin/export-antigravity.rs` |
| `REVIEW_SNAPSHOT.md` | 構成レビュー用スナップショット | [REVIEW_SNAPSHOT.md](REVIEW_SNAPSHOT.md) |
| `.betterleaks.toml` | シークレットスキャン設定（CI / pre-commit 共通） | `.betterleaks.toml` |
| `LICENSE` | ライセンス全文（AGPL-3.0-or-later） | [LICENSE](LICENSE) |

## 利用上の注意（Tier 0 境界）

設定ファイル本体は、private な実設定から秘密情報・個人環境固有値を除去した
スナップショットを `sanitized/` 配下に含みます（`public-sync` による同期）。

権限まわりの既定値は保守的な例を示しています。テンプレートを適用する際は必ず
自分の環境に合わせて見直してください。ホームディレクトリ全体を信頼済みワーク
スペースに登録したり、ツール実行の確認を常時スキップする設定は、意図を理解した
うえで利用者自身の判断で設定してください。

## ローカル検証

```bash
# sanitized/*.json の構文チェック
python3 -c 'import glob, json; [json.load(open(p)) for p in sorted(glob.glob("sanitized/*.json"))]; print("JSON OK")'

# Betterleaks によるシークレット検査（導入済み環境）
betterleaks git --no-banner --redact --config .betterleaks.toml .
```

## ライセンス

[AGPL-3.0-or-later](./LICENSE)
