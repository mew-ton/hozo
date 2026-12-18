package check

import (
	"strings"

	"github.com/mew-ton/hozo/main/internal/config"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// Unit はマニフェスト等から決まる単位の情報（cfg.Units と同じ順）。
type Unit struct {
	Language string
	// Base は単位の基底トランスパイラ名（未定 CFG_REQ13 なら ""）。
	Base string
	// Seams は継ぎ目デコレータの FQN → 宣言元のトランスパイラ名。
	Seams map[string]string
	// LanguageOptions はトランスパイラ名 → マニフェストの language_options。
	LanguageOptions map[string]map[string]any
	// Files は単位の対象ファイル（ユーザーファイルを辞書順、次に語彙ファイルを辞書順）。
	Files []string
}

// outputs は単位ごとに出力する名前空間一覧（Files に宣言を一つでも持つもの）。
func outputs(p *ir.Program, cfg *config.Config, units []Unit) [][]string {
	out := make([][]string, len(cfg.Units))
	for ni := range p.Namespaces {
		ns := &p.Namespaces[ni]
		if ns.Name == "" {
			continue
		}
		for _, i := range cfg.Covering(ns.Name) {
			if i < len(units) && declaredIn(ns, units[i].Files) {
				out[i] = append(out[i], ns.Name)
			}
		}
	}
	return out
}

// Views は Compute を実行したうえで、単位ごと・出力名前空間ごとの View を作る（bind で埋まる引数を除き合成 model を追加する）。
func Views(p *ir.Program, cfg *config.Config, units []Unit) []map[string]*ir.View {
	return Checker{}.Views(p, cfg, units)
}

// Views は ck.Outer を使って別プロジェクト op の外向き署名を反映する Views。
func (ck Checker) Views(p *ir.Program, cfg *config.Config, units []Unit) []map[string]*ir.View {
	if cfg == nil {
		cfg = config.Default("")
	}
	views := make([]map[string]*ir.View, len(cfg.Units))
	for i := range views {
		views[i] = map[string]*ir.View{}
	}
	if p == nil {
		return views
	}
	outs := outputs(p, cfg, units)
	namespaces, confs := namespaceConfigs(p, cfg, units, outs)
	ix := newIndex(p)
	c := newComputer(ix, &reporter{}, ck.Outer)
	c.computeAll()
	base := map[string]*ir.View{} // viewer → 単位によらない部分
	for i := range cfg.Units {
		for _, viewer := range outs[i] {
			b := base[viewer]
			if b == nil {
				b = c.view(viewer)
				base[viewer] = b
			}
			v := *b
			v.Config = confs[i][viewer]
			v.Files = append([]string{}, units[i].Files...)
			v.Namespaces = make(map[string][]ir.NamespaceConfig, len(namespaces))
			for k, list := range namespaces {
				v.Namespaces[k] = append([]ir.NamespaceConfig(nil), list...)
			}
			v.Entries = viewEntries(&v)
			views[i][viewer] = &v
		}
	}
	return views
}

// NamespaceConfigs は出力のある全名前空間の単位ごとの設定を返す。
func NamespaceConfigs(p *ir.Program, cfg *config.Config, units []Unit) ir.NamespaceConfigs {
	if p == nil || cfg == nil {
		return ir.NamespaceConfigs{}
	}
	namespaces, _ := namespaceConfigs(p, cfg, units, outputs(p, cfg, units))
	return namespaces
}

func namespaceConfigs(p *ir.Program, cfg *config.Config, units []Unit, outs [][]string) (ir.NamespaceConfigs, []map[string]ir.NamespaceConfig) {
	namespaces := ir.NamespaceConfigs{}
	confs := make([]map[string]ir.NamespaceConfig, len(cfg.Units))
	for i := range cfg.Units {
		confs[i] = map[string]ir.NamespaceConfig{}
		for _, name := range outs[i] {
			confs[i][name] = namespaceConfig(cfg, i, name, units[i])
		}
	}
	for ni := range p.Namespaces { // namespaces[N] は設定の順
		name := p.Namespaces[ni].Name
		for i := range cfg.Units {
			if conf, ok := confs[i][name]; ok {
				namespaces[name] = append(namespaces[name], conf)
			}
		}
	}
	return namespaces, confs
}

func namespaceConfig(cfg *config.Config, i int, name string, u Unit) ir.NamespaceConfig {
	cu := &cfg.Units[i]
	conf := ir.NamespaceConfig{
		Index:       int64(cu.Index),
		Language:    u.Language,
		Base:        u.Base,
		Out:         cu.Out,
		Dir:         cfg.Dir(i, name),
		Transpilers: append([]string{}, cu.Transpilers...),
		Options:     ir.TranspilerOptions{},
		Seams:       ir.Seams{},

		LanguageOptions: ir.TranspilerOptions{},
	}
	for k, v := range cu.Options {
		conf.Options[k] = v
	}
	for k, v := range u.Seams {
		conf.Seams[k] = v
	}
	for k, v := range u.LanguageOptions {
		conf.LanguageOptions[k] = v
	}
	return conf
}

func declaredIn(ns *ir.Namespace, files []string) bool {
	for _, d := range ns.Decls {
		if d != nil && contains(files, ir.Base(d).Span.File) {
			return true
		}
	}
	return false
}

// view は viewer から見た View の単位非依存部分を作る。
func (c *computer) view(viewer string) *ir.View {
	ix := c.ix
	v := &ir.View{
		Version: ir.Version,
		Viewer:  viewer,
		Ops:     ir.ViewedSignatures{},
	}
	var synthesized []ir.Decl
	for _, o := range ix.ops {
		vs := ir.Viewed(c.signature(o, viewer), nil, nil)
		for bi, b := range ix.p.Binds {
			if b.Namespace != viewer {
				continue
			}
			for _, pos := range c.binds.positions(bi, o) {
				if !hasPath(vs.Bound, pos.path) {
					vs.Bound = append(vs.Bound, ir.BoundPosition{Path: append([]string(nil), pos.path...), State: b.State})
				}
			}
		}
		vs.Params, synthesized = c.viewedParams(viewer, o, vs.Bound, synthesized)
		v.Ops[o.Name] = vs
	}
	prog := *ix.p
	prog.Namespaces = append([]ir.Namespace(nil), ix.p.Namespaces...)
	if ns := prog.Namespace(viewer); ns != nil && len(synthesized) > 0 {
		ns.Decls = append(append([]ir.Decl(nil), ns.Decls...), synthesized...)
	}
	v.Program = prog
	return v
}

// viewedParams は bind で埋まる位置を除いた引数列を返す（フィールドが埋まる model は `<viewer>.<op>$<path>` を合成）。
func (c *computer) viewedParams(viewer string, o *ir.Op, bound []ir.BoundPosition, synthesized []ir.Decl) ([]ir.OpParam, []ir.Decl) {
	params := make([]ir.OpParam, 0, len(o.Params))
	for _, p := range o.Params {
		path := []string{p.Name}
		if hasPath(bound, path) {
			continue
		}
		if !hasPathBelow(bound, path) {
			params = append(params, p)
			continue
		}
		q := p
		q.Type, synthesized = c.synthesize(viewer, o, path, p.Type, p.Span, bound, synthesized, map[string]bool{})
		params = append(params, q)
	}
	return params, synthesized
}

// synthesize は typ から bound 位置を除いた model を合成して ref を返す。
func (c *computer) synthesize(viewer string, o *ir.Op, path []string, typ ir.Type, span ir.Span, bound []ir.BoundPosition, synthesized []ir.Decl, visiting map[string]bool) (ir.Type, []ir.Decl) {
	m := c.ix.modelOf(typ)
	if m == nil || visiting[m.Name] || !hasPathBelow(bound, path) {
		return typ, synthesized
	}
	visiting[m.Name] = true
	defer delete(visiting, m.Name)
	name := viewer + "." + shortName(o.Name) + "$" + strings.Join(path, "$")
	synth := &ir.Model{
		Name: name, Span: span,
		SynthesizedFrom: ir.Opt(o.Name),
		Fields:          []ir.Field{},
	}
	at := len(synthesized)
	synthesized = append(synthesized, ir.Model{}) // 親を先に、入れ子の model をその後に並べる（中身は、組み立て終えてから、置く）
	for _, f := range m.Fields {
		fpath := append(append([]string(nil), path...), f.Name)
		if hasPath(bound, fpath) {
			continue
		}
		g := f
		g.Type, synthesized = c.synthesize(viewer, o, fpath, f.Type, f.Span, bound, synthesized, visiting)
		synth.Fields = append(synth.Fields, g)
	}
	synthesized[at] = *synth
	var out ir.Type = ir.Ref(name)
	if isOptional(typ) {
		out = ir.Optional(out)
	}
	return out, synthesized
}

func hasPathBelow(bound []ir.BoundPosition, path []string) bool {
	for _, b := range bound {
		if len(b.Path) > len(path) && pathEqual(b.Path[:len(path)], path) {
			return true
		}
	}
	return false
}
