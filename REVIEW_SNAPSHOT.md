# Antigravity 設定レビュー用スナップショット

このファイルは `~/.gemini/` および `~/.agents/AGENTS.md` から許可リスト抽出・マスク処理を行って生成した、
Gemini アプリによる設定レビュー用の要約です。生成元は `bin/export-antigravity.rs` です。

## 1. リポジトリ内の参照ファイルマップ

| リポジトリ内パス | 元ファイル | 内容・用途 |
| --- | --- | --- |
| `rules/GEMINI.md` | `~/.gemini/GEMINI.md` | Antigravity グローバル指示（絶対パスを `$HOME` 化） |
| `rules/AGENTS.reference.md` | `~/.agents/AGENTS.md` | 全ハーネス共通指示の参照コピー（クロスチェック用） |
| `sanitized/config.json` | `~/.gemini/config/config.json` | 権限・プラグイン・sidecar 設定（ホスト名・長大許可・UUID をマスク） |
| `sanitized/antigravity-cli-settings.json` | `~/.gemini/antigravity-cli/settings.json` | Antigravity CLI 既定モデル・権限・信頼ワークスペース |
| `sanitized/gemini-cli-settings.json` | `~/.gemini/settings.json` | Gemini CLI 側設定（Antigravity CLI との住み分け確認用） |
| `sanitized/mcp-audit.json` | `mcp_config.json` + `mcp.example.json` | MCP サーバの接続先ホスト・キー名・インライン秘密警告（生値は非出力） |
| `sanitized/inventory.json` | `~/.gemini/config/{skills,plugins}` | スキル symlink/実体・プラグイン有効数・意図的除外パス一覧 |

## 2. セキュリティ・権限設定の要点

- **コマンド自動実行 (`autoExecutionPolicy`)**: `CASCADE_COMMANDS_AUTO_EXECUTION_EAGER`
- **権限プリセット (`permissionPreset`)**: `AGENT_PERMISSION_PRESET_TURBO`
- **ターミナルサンドボックス (`enableTerminalSandbox`)**: `false`
- **ワークスペース外アクセス (`nonWorkspaceFileAccessPolicy`)**: `AGENT_SETTING_POLICY_ALLOW`
- **リモートコントロール (`remoteControlEnabled`)**: `true`（ホスト名は `<REDACTED>`）
- **常時許可ルール (`globalPermissionGrants.allow`)**: 全 17 件（うち長大・代入・改行含む 5 件を縮約マスク）
- **Antigravity CLI 設定**: `model=Gemini 4 Hydrogen (Medium)`, `toolPermission=always-proceed`
- **信頼済みワークスペース (`trustedWorkspaces`)**:
  - `$HOME/work/-`
  - `$HOME`
  - `$HOME/work/rustscript/システム診断`
- **Gemini CLI 設定 (`~/.gemini/settings.json`)**:
  - `defaultApprovalMode`: `auto_edit`
  - `debugKeystrokeLogging`: `true`
  - `toolSandboxing`: `false`
  - `disableYoloMode`: `false`
  - `agents.browser.confirmSensitiveActions`: `false`
  - `security.auth.selectedType`: `gemini-api-key`

## 3. ルール二重管理の状況

- `rules/GEMINI.md`（正本 `~/.gemini/GEMINI.md`）: 14546 バイト / 115 行
- `rules/AGENTS.reference.md`（参照 `~/.agents/AGENTS.md`）: 15679 バイト / 189 行
- 両者間で役割分担の重複、古い表記、または指示の矛盾がないか突き合わせレビューが必要です。

## 4. プラグイン棚卸し

- `config.json` 登録数: 32 件（有効: 1 件 [`swarm`] / 無効: 31 件）
- `~/.gemini/config/plugins/` 配下の実ディレクトリ数: 32 個

## 5. スキルの分断状況

- `~/.agents/skills/` への symlink: 88 本
- `~/.gemini/config/skills/` 内のローカル実体ディレクトリ: 21 本

未統合のローカル実体スキル一覧:

- `accidental-data-loss-prevention`
- `bigquery-data-transfer-service`
- `building-data-apps`
- `data-autocleaning`
- `dataform-bigquery`
- `dbt-bigquery`
- `developing-with-bigquery`
- `discovering-gcp-data-assets`
- `federate-lakehouse-catalog`
- `gcloud-auth-verification`
- `gcp-composer-troubleshooting`
- `gcp-data-pipelines`
- `gcp-dataflow`
- `gcp-pipeline-orchestration`
- `gcp-pipeline-resource-provisioning`
- `gcp-spark`
- `managing-python-dependencies`
- `ml-best-practices`
- `notebook-guidance`
- `skill-repair`
- `tdd`

## 6. MCP 監査結果

| サーバ名 | 種別 | 接続先 / コマンド | env キー | header キー | 秘密直書き警告 | agents 例と一致 |
| --- | --- | --- | --- | --- | --- | --- |
| `context7` | `remote` | `https://mcp.context7.com` | `-` | `Authorization` | **headers.Authorization** | Yes |
| `context7-admin` | `remote` | `https://admin.mcp.context7.com` | `-` | `-` | なし | No |
| `deepwiki` | `remote` | `https://mcp.deepwiki.com` | `-` | `-` | なし | Yes |
| `exa` | `remote` | `https://mcp.exa.ai` | `-` | `-` | なし | Yes |
| `firefox` | `local` | `npx` | `-` | `-` | なし | Yes |
| `io.github.ChromeDevTools/chrome-devtools-mcp` | `local` | `npx` | `-` | `-` | なし | No |
| `io.github.github/github-mcp-server` | `remote` | `https://api.githubcopilot.com` | `-` | `Authorization` | なし | No |
| `jarvis` | `remote` | `http://127.0.0.1:8082` | `-` | `x-jarvis-admin-token` | **headers.x-jarvis-admin-token** | Yes |
| `memory` | `remote` | `https://memory-mcp.<redacted>` | `-` | `Authorization` | なし | Yes |
| `microsoft/playwright-mcp` | `local` | `npx` | `-` | `-` | なし | No |
| `notebooklm` | `local` | `$HOME/.local/bin/notebooklm-mcp` | `-` | `-` | なし | No |
| `notebooks` | `local` | `node` | `-` | `-` | なし | No |
| `rustxng` | `local` | `$HOME/.local/bin/rustxng` | `-` | `-` | なし | Yes |
| `serena` | `local` | `$HOME/.local/bin/serena` | `ANDROID_APP_PATH, PYTHONUNBUFFERED` | `-` | なし | Yes |
| `tavily-mcp` | `remote` | `https://mcp.tavily.com` | `-` | `DEFAULT_PARAMETERS` | なし | Yes |
| `visualization` | `local` | `node` | `-` | `-` | なし | No |

- **要対応（秘密直書き検出）**: `context7` の `headers.Authorization` が環境変数参照ではなく生値として設定されています。
- **要対応（秘密直書き検出）**: `jarvis` の `headers.x-jarvis-admin-token` が環境変数参照ではなく生値として設定されています。
- `~/.agents/mcp.example.json` 側のみに存在するキー（8 件）:
  - `agentrouter-capabilities`
  - `chrome-devtools`
  - `github`
  - `local-llm`
  - `lsp`
  - `playwright`
  - `sqlite`
  - `timemcp`

## 7. 意図的にリポジトリから除外した機密・状態ファイル

- `~/.gemini/antigravity-cli/antigravity-oauth-token`: ローカルに存在（除外済）
- `~/.gemini/antigravity-cli/brain/`: ローカルに存在（除外済）
- `~/.gemini/antigravity-cli/conversation_summaries.db`: ローカルに存在（除外済）
- `~/.gemini/antigravity-cli/conversations/`: ローカルに存在（除外済）
- `~/.gemini/antigravity-cli/plugin_data/`: ローカルに存在（除外済）
- `~/.gemini/antigravity-ide/`: ローカルに存在（除外済）
- `~/.gemini/config/mcp_config.json`: ローカルに存在（除外済）
- `~/.gemini/gemini-credentials.json`: ローカルに存在（除外済）
- `~/.gemini/google_accounts.json`: ローカルに存在（除外済）
- `~/.gemini/oauth_creds.json`: ローカルに存在（除外済）

## 8. Gemini アプリ向け推奨レビュー観点

<!-- markdownlint-disable MD013 -->
1. **過剰な権限緩和の妥当性**: `permissionPreset: AGENT_PERMISSION_PRESET_TURBO` + `autoExecutionPolicy: CASCADE_COMMANDS_AUTO_EXECUTION_EAGER` + `enableTerminalSandbox: false` + `nonWorkspaceFileAccessPolicy: AGENT_SETTING_POLICY_ALLOW` + `toolPermission: always-proceed` + `trustedWorkspaces` (3 件) の組み合わせにリスクがないか。
2. **ルール二重管理の整理**: `rules/GEMINI.md` と `rules/AGENTS.reference.md` の重複・役割分担の曖昧さ・陳腐化記述がないか。
3. **MCP 設定の秘密管理と正本統合**: インライン秘密警告（`context7`, `jarvis`）の `${ENV}` 化と、`~/.agents/mcp.json` からの単一ソース化。
4. **プラグイン・スキルの棚卸し**: 無効プラグイン 31 件の整理と、ローカル実体スキル 21 本の統合要否。
5. **Antigravity CLI と Gemini CLI の設定整合性**: `antigravity-cli-settings.json` と `gemini-cli-settings.json` の競合や不要設定。
<!-- markdownlint-enable MD013 -->
