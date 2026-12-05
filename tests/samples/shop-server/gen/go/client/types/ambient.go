// 仕様の外の値（client.hozo の ambient）。人が書く（plugins/go/spec/go.hozo の Requirement.GO_REQ4 の「exception」の ambient の行）。
// 生成したコードは、この名前を直に使う。基底は、このファイルを出さない。

package types

// DefaultNotice は、画面に出す、失敗の知らせの、既定の文言（ambient client.defaultNotice）。
const DefaultNotice = "うまくいきませんでした。もう一度お試しください。"
