// ドライバを import するだけのファイル: このディレクトリの go mod tidy が、ドライバの依存を go.sum に残すため（go.mod の頭のコメント）。
package driver

import _ "modernc.org/sqlite"
