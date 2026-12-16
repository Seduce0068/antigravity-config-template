# antigravity-config-template

Antigravity CLI（`agy`）の設定ファイルを、秘密情報を除去したテンプレートとして公開するためのリポジトリです。

## 含まれるもの

| パス | 内容 |
| --- | --- |
| `README.md` | 本ファイル |
| `LICENSE` | ライセンス全文 |

設定ファイル本体は、private な実設定からサニタイズ（秘密情報・個人環境固有値の除去）したスナップショットを同期する運用を前提としています（public-sync による初回同期）。同期前の段階では設定ファイルは含まれません。

## ライセンス

[AGPL-3.0-or-later](./LICENSE)
