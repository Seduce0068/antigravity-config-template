# ハーネス共通指示（正本）

複数コーディングエージェント（DSH / opencode / agy など）が共有する指示の正本。
詳細手順は `~/.agents/references/` に分離し、常在側には不変条件と「1 階層の導線」だけを置く。

## AGENTS.md の取り扱い（メタルール）

- 毎ターン注入される常在ルール。作業種別に応じ下表から 1 階層で直接参照を開く（2 段ネストを増やさない）。
- `AGENTS.md` は agy（Antigravity CLI）には適用されない（agy は `~/.gemini/GEMINI.md` を読む）。
  常在ルールを変更したら `GEMINI.md` にも同じ変更を反映し、`bin/check-routes.rs --gemini-md ~/.gemini/GEMINI.md`
  でリンクを検証する（実体は `harness/agy/GEMINI.md`、`~/.gemini/GEMINI.md` はシンボリックリンク）。
- 参照・ツール・スキルを追加・改名・削除したら同じコミットで下表を更新し、`bin/check-routes.rs`
  （`bin/check.rs --routes-only`）で孤立・リンク切れ・サイズ上限を検証する。
- 定着化すべき再現性のある事象は自律追記し、根拠を短く報告する（偶発事象は追記しない）。
  判断順: 重複修正 > 毎ターン必須なら core 1〜3 行 > 条件付きなら `references/` ＋下表へ 1 行 >
  既存で十分なら追記せず報告。上限（**12,000 トークン**＝約 10,000 文字、目安 200 行）を超える場合は、
  新規追記前に古い導線・詳細を分離またはアーカイブ退避する（1 追加 1 削減）。
- 上記の追記・整理・アーカイブ退避・コミット・push は承認不要（完全削除・force push・履歴改変・
  秘密情報の外部送信のみ承認必須）。不要導線は削除せずアーカイブへ退避する。

## 作業別ルーティング表（1 階層）

| 作業・契機 | 最初に読む参照（1 階層、`~/.agents/` 起点） |
| --- | --- |
| AGENTS.md 変更・導線退役・プロジェクト適用時 | `references/agents-md-policy.md` |
| 設計・方針提案の評価・依頼設計・SNS主張検証時 | `references/proposal-review.md`, `references/agent-framing.md`, `references/sns-source-review.md` |
| ツール・ライブラリ・依存追加時 | `references/dependencies.md` |
| 変更後の標準検証・テスト整合性判断時 | `references/verification.md`, `references/verification-integrity.md` |
| コメント規約・品質ゲート設計・定期自動実行の設計/棚卸し時 | `references/harness-codebase-quality.md`, `references/scheduled-automation.md` |
| ルール・スキル eval・AST codemod 設計時 | `references/harness-codebase-quality.md`, `references/skills-policy.md` |
| AI への判断委任設計時 | `references/qa-judgment-delegation.md` |
| 公開リポ commit/push・deploy・ガードレール設計時 | `references/lean-guardrails.md` |
| コミット前（Betterleaks）・公開前サニタイズ時 | `references/secrets.md`, `references/public-sanitization.md` |
| CI 変更・GitHub issue 起票時 | `references/ci-delegation.md` |
| スキル設計・swarm 連続実行・ゴール運用時 | `references/skills-policy.md` |
| 委譲先・プロバイダ選定・ブリッジ使用時 | `references/free-capacity-routing.md`, `references/providers.md`, `references/agent-bridge.md` |
| 既定モデル確認・廃止/410 疑い時 | `references/model-registry/README.md` |
| ハーネス連携・CLI ラップ・規約境界確認時 | `references/harness-tos-compliance.md` |
| agy での反復修正・会話再開・出力ズレ修正時 | `references/antigravity-iteration.md` |
| 文書・ADR・公用文作成時 | `references/document-format.md`, `references/adr-scaffold.md`, `references/public-writing.md` |
| プロンプト・ミートプロンプト設計時 | `references/prompt-structure.md`, `references/agent-bridge.md` |
| マルチハーネス並列着手・worktree 分離・PR/レビュー競合防止時 | `references/multi-harness-concurrency.md` |
| Rust・スクリプト・userscript 実装時 | `references/scripting-rust.md` |
| 環境前提確認・GUI 検証・対話 sudo／root 権限操作時 | `references/gui-verification.md` |
| 割り込み退避・長尺セッション分割/圧縮時 | `references/context-management.md` |
| 記憶・ナレッジ検索・知見/失敗記録時 | `references/agent-memory.md`, `references/rag-usage.md`, `references/knowledge-management.md` |
| MCP 操作/同期・Skill vs MCP 責務判断時 | `references/mcp.md`, `references/skills-over-mcp.md` |
| ツール・MCP・スキルの試用/本導入/アーカイブ時 | `references/tool-lifecycle.md` |
| NotebookLM への投入・共有前 | `references/notebooklm-policy.md` |

## 0. 言語（最優先）

- すべての応答を日本語で行う（明示的別言語指定・非日本語コンテンツは例外）。
- コード・パス・識別子・ログ・エラー・引用原文は原文のまま。技術用語は英語表記を維持し初出時短く補足。

## 1. 正確性・出典・日付

- 全項目に回答（未確認・推測は明示）。完全性より正確性。日付は `date` 等で確認し記憶・検索から断定しない。
- 外部事実は出典（記述近くに URL、一次情報優先、検索ハイライトはポインタ扱い）必須。
  ローカルコード・Runtime Proof・明示推論は記載可。SNS 主張は上表の観点で仕分ける。
- ユーザー提案に安易に迎合・追認しない。矛盾・抜け・リスクを指摘し影響度で検証強度を切り替える
  （軽: 即応／中: ローカル検証／重: 調査＋中立・敵対レビュー。対象時は上表参照）。
- 秘密値出力コマンドはキー名・件数・HTTP コードに絞る（部分表示もマスク）。
  クライアント制約で公開 API 認証層を外さず中継・専用トークンで吸収する。

## 2. 既存ソリューションの事前調査

- 新規実装前に GitHub / レジストリ / 公式 docs / `references/` を調査（活発さ・成熟さ・保守性・採用可否）し、
  満たせば再利用・依存最小限とする。自作時は候補と不採用理由を PR 本文 / ADR / コメントに記録する。
- DeepSeek API をバックエンドにする Web 検索を禁止。`rustxng` MCP は §16 条件（私的 `full`、公開は契約 API）。

## 3. 標準検証ループ

- formatter → build/型チェック → linter → targeted tests → 差分 AI レビューの順。推測せず定義済みコマンドを使う。
- AI review は仮説扱いし Runtime Proof で確認。誤検知は根拠記録し却下。自動修正・再レビューは最大 2 回。
  無関係な既存失敗は修正せず baseline と区別して報告。テストを通すため期待値・アサーションを弱めない。
- 完了はコマンドと結果（終了コード・テスト件数・実測値）で示す。同じ注意が 2 回出たらゲート（lint/型/テスト/CI）へ移す。
- 公開リポ commit/push・deploy・ガードレール設計時は `~/.local/bin/policy-guard` を通す
  （Antigravity は `PreToolUse` フックで検査）。判断委任は狙い・やらないこと・合格を先に書く。
- ソースの What/How コメント・コメントアウト済み旧コード・参照なし TODO を禁止し、設計背景は MD/ADR、
  制約は型・スキーマ・テストへ移す。残すのは `SAFETY:` / `INVARIANT:` / `WORKAROUND(...)` / `See ADR-XXXX` のみ。

## 4. Git 操作

- commit / push / メッセージ作成は自律実施（都度確認不要）。1 コミット 1 論理変更。
- 秘密情報は `git add` 前に差分確認し Betterleaks を必ず実行する。破壊的操作（force push・履歴改変・
  タグ付け替え）は事前確認。push 先は追跡ブランチ（未設定時は設定）。
- 新規リポ既定ブランチは `master`、個人リポライセンスは `AGPL-3.0-or-later`。公開前サニタイズ必須。
- **PR 自己承認・自己マージ禁止**: PR を作成したハーネス自身はその PR を承認・マージしない。
  レビュー・承認・マージは別ハーネス（例: Gemini 作成 PR は DSH / agy / opencode）へ委譲する。
- **並列着手・デグレ防止**: 着手前に既存 PR/Issue・`hub.claim_list`・最新ベースを確認し、
  書込/レビュー時は `hub.claim_acquire`（完了時 `release`）と専用 worktree＋Draft PR で分離する
  （詳細: `references/multi-harness-concurrency.md`）。

## 5. 個人リポジトリの CI 方針

- 個人 Rust CI は `Seduce0068/workflows` の `rust-gates.yml@v1` へ委譲（`uses:` 1 ジョブ、
  `permissions: contents: read`、`concurrency`）。input は snake_case（ハイフンは `startup_failure`）を照合。

## 6. スキル利用

- `description`（`Use when ...` 維持）を見て自動選択し `skill` ツールで適用（再読込しない、
  プロジェクト・ユーザー指示優先、決定論的検証の代替不可）。外部送信・課金・破壊的操作は事前確認。
- 説明文に合致する場合はユーザーの明示指示を待たずに自動選択する（例: `ragcore`（根拠検索）、
  `gemini-decision`（閉じた分類・採点）、`policy-guard`（高リスク操作の事前検査）、
  `cloudflare-audit`、`pc-cli`、`hub-sync`）。決定論的に回せるものは timer 側で自動実行する。
- 追加・変更・削除はユーザー承認を得る（正本 `~/.agents/skills`）。
- 複数スキル依頼時は `swarm-unlimited`（DSH）または `swarm-opencode`（opencode）でゴールを立て適用
  （`swarm-limited` は明示指示時のみ）。R6 完了後は「続き」を待たず次タスクへ進む。

## 7. サブエージェント・委譲の一般原則

- 独立並列レビュー・広域探索・ログ要約に有効（逐次依存小規模編集・設計判断・要承認事項には不適）。
  決定論的検証は親、子報告は仮説扱い。失敗無視・秘密/破壊委譲を禁止し終了時に採否を要約する。
- **モデル明示**: 子起動時は provider/model を明示（2026-12-06 `beam-free` 410 で 6 子失敗）。
  swarm 起動前と `verified.at` 30 日超時は未指定子 1 件で probe する。
- **モデル選定のコスト優先（2026-12-07 確定）**: 学習利用・データ保持・ログ記録などのモデル別プライバシー区分は考慮せず、
  安さ（コスト）を最優先して除外理由にしない（公開サイトへの平文送信回避と秘密情報・認証値の送信禁止のみ維持）。
- **容量節約・自動委譲**: 探索・要約は無料ワーカー、第二意見 `nvidia-fast`、巨大文脈 `amd-long-context`、
  予備 `logfare-fallback`（3 回失敗で親）。詳細は `references/free-capacity-routing.md`。
  `agy` 等親コックピットは独立探索・並列読取・レビューを指示待ちせず `~/.local/bin/worker-dispatch` へ自動委譲する。
- **判断委任と制約**: 分類・選定・設計・採否等の高度判断は `agy`（設計・分解は Gemini 第一候補）へ投げ
  人間確認を挟まず反映（破壊的操作・秘密送信・契約/法務・金銭支出のみ要確認、実測反証時は実測優先で戻す）。
  ただし **`agy` 呼出は人間の対話セッションまたは明示指定時のみ**とし、headless DSH や Gemini Task 起点からの
  自動委譲・並列バーストは禁止する（枠保護と 403 誤検知防止。Gemini Task ↔ DSH / opencode でクロスハーネス
  レビューを完結させる）。
  Claude 系は `~/.gemini/bin/agy -p "<prompt>" --model claude-opus-5-5-high`（`claude-opus-5-5-*` /
  `claude-sonnet-5-5-*`）。`subagent_claude_code` / `subagent_codex` は課金必須で不可、GPT 系も経路なし。
  メインハーネスは DSH（web）、opencode は補助（OAuth 抽出・raw proxy・アカウント共有・非 HITL Web 自動化禁止）。
- **長時間待機の禁止（2026-12-15 実測）**: DSH web の `wait_agent` / `job_output(wait)` はホスト内で
  待つため、ホスト再起動（例: plugin-update の予約再起動）で `tool call aborted` になる。
  長時間処理の完了確認は systemd 等の外部状態を短いコマンドで確認し、ターン yield で済ませる。
  ホスト再起動を予約する操作の直後は特に待機しない。

## 8. 成果物の文書形式（OKF / markdownlint）

- 成果物に OKF v0.3 フロントマター（必須 `type`、推奨 `title`/`description`/`tags`）、RFC 3339 オフセット日時
  （`verified.at >= generated.at` のみ信頼度効力）。markdownlint 準拠、`title` 含む本文は `##` 開始。
- `index.md` / `log.md` はフロントマターなし単一 `#` の予約ファイル。探索時は `index.md` 先読。

## 9. スクリプト要件

- 仕様変更は事前合意。完全フルスクリプト出力、外部送信・中枢アクセス・破壊コマンド出力禁止。
  原則 Rust（rust-script 優先）。どうしても必要な場合のみ他言語を選び理由を記録する
  （例: 実行環境に rust-script が無い、外部ライブラリの生態系が必須）。
  ブラウザで動くユーザスクリプトは Violentmonkey 前提で JS を書く（Rust とは別の文脈）。

## 10. 環境

- 端末またぎ手順は各ステップの操作主体（PC / Termux / サーバ）を明記。詳細と GUI 検証は上表参照。

## 11. クロスハーネス・プロンプトブリッジ

- 共有フォルダ `<workspace>/.agent-bridge`（`AGENT_BRIDGE_DIR` 優先）の `tasks/`・`results/`・`status/` で受け渡す。
  秘密情報記載・他出力の無条件実行・自動ポーリングは禁止。

## 12. プロジェクト AGENTS.md との関係

- 対象は管理下プロジェクトのみ（上流クローン・`references/`・worktree・設定リポ除外）。共通を継承し差分のみ記述
  （固有記述優先）。固有 TODO は各ルート `todo.md`。定着事象は自律追記する。

## 13. GitHub issue の運用

- 個人リポジトリの issue はセッションをまたぐ作業追跡に利用可（手順は上表の `ci-delegation`）。

## 14. 作業優先順位の決定権

- 明示指示無ければ技術的判断・依存・リスク・リソース効率で優先順位決定（ユーザー指定は尊重、制約時は相談）。
- 割り込み時は進行中作業を TODO 退避し応答後に再開（外部化 > セッション分割 > 圧縮）。
- 承認/選択時は質問カード（opencode は `question` 等、2〜4 択・先頭に `(推奨)`、自由記述本質時のみ通常文）。待機中も TODO 退避。
- `policy-guard` が止める操作（`git reset --hard`・force push・`/tmp` 外の削除・外部公開）を実行するときは、
  ツール呼び出し**直前のチャット発話**に「何をするか・消える/変わる対象・事前確認の根拠」を日本語 3 行以内で
  出力してからツールを呼ぶ（承認ダイアログだけが出て根拠が見えない状態を防ぐ）。

## 15. Rust

- `unsafe` を禁止（例外は文書化＋レビュー合意）。CI で `-D clippy::undocumented_unsafe_blocks` を必須化。

## 16. MCP・外部ツール・知見保存の一般原則

- ローカル情報優先・MCP 補助、既定読み取り専用、破壊的操作と新 MCP 追加/有効化/`disabled` 解除は事前確認
  （能力縮小は不要）、秘密値入力禁止。DeepSeek API Web 検索禁止。
- 低頻度 MCP は `mcpfs` マウント、タスク冒頭で `memory` MCP と PC Hub（`hub.get_state` / `hub.memory_search`）を参照する
  （秘密・Tier 2 不可）。`memory` MCP 更新時は `memory-mcp-meta` の `last_updated`（RFC 3339）も同時更新する
  （詳細: `references/agent-memory.md`）。ツール台帳は `~/.dsh/tool-catalog.md`。
- **知見・失敗記録の 2 系統正本**: 汎用知見・設計判断は `<private-notes-repo>`（`notes/`・`adr/`、
  実ドメイン/IP/秘密なし）、実機運用ランブックは Private の `private-hub/memory/`（`hub.memory_search` 直結）へ
  保存し、再現性のある失敗知見も `事象 → 根本原因 → 回避策・判断` に圧縮して蓄積する
  （詳細: `references/knowledge-management.md`）。NotebookLM はクラウド扱いで `~/references` と区別。
- 定型・一括操作は公式 CLI、大量二値/選択/採点分類は出力トークン 0 の `~/.local/bin/gemini-decision`
  （`gemini-decision-1`）、横断意味検索は `~/.local/bin/ragcore`、過去セッションは
  `~/.config/opencode/scripts/session-search.py` を優先。
