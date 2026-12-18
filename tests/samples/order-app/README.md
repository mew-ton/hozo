# サンプル `order-app`

注文を受けて製作・梱包・発送する店のアプリ（サーバー・外部連携・客画面・担当者画面）を **仕様だけ** で書いたサンプルです（`sample.json` は `{ "specOnly": true }`、コード生成単位や手書きコードは持ちません）。サンプル規約は [`../README.md`](../README.md) を参照してください。

## 概要

- **対象業務**: ダウンロード商品（`DigitalGoods`）・受注製作（`MadeGoods`）・在庫商品（`StockedGoods`）が混在する注文を扱い、送料上限同意 → 支払枠確保 → 製作/ピッキング → 梱包・送料確定 → 請求確定・送り状発行 → 引き渡しまでをモデル化します。
- **対象外**: 受付後キャンセル・返品、分割発送、管理マスタ登録画面、顧客アカウント。

## 入力構成

| パス | 内容 |
|---|---|
| `hozo.toml` | `sources` と標準語彙のみ（`[[emit]]` なし） |
| `type.hozo` | 共有の値型・認証例外（`type`） |
| `domain/` | サーバー業務概念 11 名前空間（`catalog`・`ordering`・`inventory`・`payment`・`production`・`download`・`shipping`・`carrier`・`staff`・`notice`・`fulfilment`） |
| `api/` | HTTP 入口 3 名前空間（`shopApi`・`staffApi`・`hooks`） |
| `external/` | 外部仕組み 4 名前空間（`psp`・`carriergw`・`assets`・`mailer`） |
| `web/` | ブラウザ画面 2 名前空間（`storefront`・`backoffice`） |
| `vocab/` | サンプル固有語彙 6 名前空間（`clock`・`nav`・`outside`・`pact`・`smtp`・`webhook`） |

```
storefront ──▶ shopApi ─┐                       ┌─▶ catalog
backoffice ──▶ staffApi ├─▶ fulfilment ─────────┼─▶ ordering ──▶ catalog, inventory, shipping
psp, carriergw ─▶ hooks ┘     │                 ├─▶ payment  ──▶ psp
                              │                 ├─▶ production / download / shipping / carrier / notice
                              └─（入口は概念の op を直接呼ぶこともある）
```

## 関連する未決事項

このサンプル執筆で見つかった未決論点は GitHub Issue で管理しています（過去の検討ログは git 履歴を参照）。

- 未整理の論点: 未決: #743
- 言語・型・配線: 引数値で決まる遷移（未決: #736）、同一値の複数分類絞り込み（未決: #736）、`for` 書き直し（未決: #743）、粒度・不変条件（未決: #743）、PRD 連携（未決: #151）
- 語彙・非同期: `http`/`db`/`browser.page` 語彙拡張（未決: #743、パス引数は #738、行遷移の `db` 語彙は未決: #736）、非同期再実行（未決: #736）

## 確かめ方

```bash
(cd tests && go test . -run TestSamples/hozoc-old/order-app -count=1 -v)
```
