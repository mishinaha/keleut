# diktor c27679c の写しに、修飾名の解決の試作を当てる(1 回だけ実行する)
import io,sys
R='~/keleut-runs/261216-plan/copies/names/lib/'
def sub(path, pairs):
    s=open(R+path,encoding='utf-8').read()
    for old,new in pairs:
        n=s.count(old)
        if n!=1: sys.exit(f'{path}: {n} 件: {old[:80]!r}')
        s=s.replace(old,new)
    open(R+path,'w',encoding='utf-8').write(s)

sub('decls.ml',[
# 表
('''   型とコンストラクタは同じ名前を持てるので、表を分ける。
   `unit_qualifiers` は、修飾名 `M.x` の先頭にある module 名かクラス名を、
   内部名に置き換えるための表である。
''','''   型とコンストラクタは同じ名前を持てるので、表を分ける。
   `unit_synonyms` は、module の型の修飾名 `M.T` も引く。
   項目を持つのは、その単位の module の型と、import した module の公開の型だけである。
   `unit_modules` は、修飾名 `M.x` の先頭にある module 名から内部名を引く表である。
   クラスと module は同じ名前を持てるので、クラスの名前はこの表に入れず、`unit_classes` から引く。
   値の修飾名 `M.x` は、module `M` の値、クラス `M` のメソッド、接頭辞のない名前の順に、
   値の環境にあるものを探す(`resolve_value`)。
   接頭辞のない名前は、標準環境の値か、起点の宣言である。
   同じ修飾名を持つ宣言が 2 個以上あればエラーにするので、探す順は結果に影響しない。
   その検査は、平坦化(§11.42)と import の処理(§11.45)が行う。
'''),
('''(* 修飾名の先頭の要素。(単位, module 名かクラス名) → 内部名 *)
let unit_qualifiers : (unit_id * string, string) Hashtbl.t = Hashtbl.create 16
''','''(* 修飾名の先頭の要素。(単位, module 名) → 内部名 *)
let unit_modules : (unit_id * string, string) Hashtbl.t = Hashtbl.create 16
'''),
('''(* 修飾名 M.x の先頭の要素を、現在の単位での内部名に置き換える *)
let qualify name =
  if String.length name > 0 && name.[0] = '%' then name
  else
    match String.index_opt name '.' with
    | Some i -> (
        match Hashtbl.find_opt unit_qualifiers (!current_unit, String.sub name 0 i) with
        | Some h -> h ^ String.sub name i (String.length name - i)
        | None -> name)
    | None -> name
''','''(* 値の修飾名 M.x を、現在の単位での内部名に置き換える。
   module M の値、クラス M のメソッド、接頭辞のない名前の順に、`bound` が真を返すものを探す。
   どれも真を返さなければ、name をそのまま返す。
   修飾のない名前も、そのまま返す *)
let resolve_value ~(bound : string -> bool) name =
  match String.index_opt name '.' with
  | None -> name
  | Some i ->
      let head = String.sub name 0 i and rest = String.sub name i (String.length name - i) in
      let in_module = Option.map (fun h -> h ^ rest) (Hashtbl.find_opt unit_modules (!current_unit, head)) in
      let in_class =
        Option.map (fun c -> Type.name_of c ^ rest) (Hashtbl.find_opt unit_classes (!current_unit, Type.intern head))
      in
      let candidates = List.filter_map Fun.id [ in_module; in_class ] in
      Option.value ~default:name (List.find_opt bound candidates)
'''),
('''let resolve_con_global c =
  let c = Type.intern (qualify (Type.name_of c)) in
  match''','''let resolve_con_global c =
  match'''),
('''let resolve_con c =
  let c = Type.intern (qualify (Type.name_of c)) in
  match''','''let resolve_con c =
  match'''),
('''   修飾子は、`qualify` と同じく、現在の単位の修飾子の表で内部名に置き換えてから比較する。
''','''   修飾子は、現在の単位の module の表で内部名に置き換えてから比較する。
'''),
('''(Hashtbl.find_opt unit_qualifiers (!current_unit, q)) = v.vis_module''','''(Hashtbl.find_opt unit_modules (!current_unit, q)) = v.vis_module'''),
('''  Hashtbl.reset unit_qualifiers;''','''  Hashtbl.reset unit_modules;'''),
('''      snapshot_tbl unit_qualifiers;''','''      snapshot_tbl unit_modules;'''),
])

sub('elab.ml',[
('''      let name = Decls.qualify (show_long_id li) in
''','''      let name = Decls.resolve_value ~bound:(fun x -> SMap.mem x env.values) (show_long_id li) in
'''),
# 平坦化
('''let flatten_modules ?(imported_types = []) ?(unit''','''(* module M の値 x と型クラス M のメソッド x が、同じ修飾名 M.x を持つときの診断。
   平坦化と、import した名前との衝突の検査(§11.45)が使う *)
let qualified_clash m x =
  type_error
    ("module " ^ m ^ " の " ^ x ^ " は型クラス " ^ m ^ " のメソッド " ^ x
   ^ " と修飾名が衝突します(module か メソッドを改名してください)")

let flatten_modules ?(imported_types = []) ?(unit'''),
('''  let qualifier name =
    let q = Decls.mark_spelling unit name in
    if marked then Hashtbl.replace Decls.unit_qualifiers (unit, name) q;
    q
  in
''','''  let module_spelling name =
    let q = Decls.mark_spelling unit name in
    if marked then Hashtbl.replace Decls.unit_modules (unit, name) q;
    q
  in
'''),
('''      | T.DClass c ->
          ignore (qualifier c.T.cls_name);
          [ (bdata0''','''      | T.DClass c ->
          let cname = c.T.cls_name in
          List.iter
            (fun (v : T.class_val) ->
              let x = v.T.cv_name in
              (* 組み込みの修飾名(Ref.get など)は、module の値と同じく、クラスのメソッドでも宣言できない *)
              if (not !Decls.in_prelude) && List.mem_assoc (cname ^ "." ^ x) !Decls.builtin_ops then
                type_error
                  ("型クラス " ^ cname ^ " の " ^ x ^ " は組み込みの " ^ cname ^ "." ^ x
                 ^ " と同名です(組み込みの名前は宣言できません)");
              (* 対話的な実行の前の入力で、同じ修飾名の値を module が宣言している *)
              if Hashtbl.mem Decls.module_val_synonyms (Decls.mark_spelling unit cname, intern x) then
                qualified_clash cname x)
            c.T.cls_vals;
          [ (bdata0'''),
('''          let sname = qualifier mname in
''','''          let sname = module_spelling mname in
'''),
('''                  type_error
                    ("module " ^ mname ^ " の " ^ x ^ " は型クラス " ^ mname ^ " のメソッド " ^ x
                   ^ " と修飾名が衝突します(module か メソッドを改名してください)")
''','''                  qualified_clash mname x
'''),
('''                Decls.(Hashtbl.replace module_con_synonyms (sname, intern name) (intern qual));
''','''                Decls.(Hashtbl.replace module_con_synonyms (sname, intern name) (intern qual));
                (* 起点でない単位では、修飾名 M.T を単位の別名から引く *)
                (if marked then
                   let short = intern (mname ^ "." ^ name) in
                   Hashtbl.replace Decls.unit_synonyms (unit, short) (intern qual));
'''),
# import
('''type import_kind = KValue | KType | KCtor | KClass | KModule
''','''(* KQual は値の修飾名 M.x で、module の公開の値と型クラスのメソッドを数える *)
type import_kind = KValue | KType | KCtor | KClass | KModule | KQual
'''),
('''   所属は、コンストラクタでは型の名前、クラスのメソッドでは method で、それ以外は空である *)
''','''   所属は、コンストラクタでは型の名前、クラスのメソッドの非修飾名では method、
   修飾名では class か module で、それ以外は空である *)
'''),
('''          List.iter (fun (m, _) -> claim loc src KValue m ("m:" ^ name_of o ^ "." ^ m) "method") methods
''','''          List.iter (fun (m, _) -> claim loc src KValue m ("m:" ^ name_of o ^ "." ^ m) "method") methods;
          List.iter (fun (m, _) -> claim loc src KQual (x ^ "." ^ m) ("m:" ^ name_of o ^ "." ^ m) "class") methods
'''),
('''                  if y = x then claim loc src KType x (name_of o) "";
                  claim_ctors loc src y cs
              | _ -> ())
''','''                  if y = x then claim loc src KType x (name_of o) "";
                  claim_ctors loc src y cs
              (* キーは宣言ごとでなく修飾名ごとに作る。
                 1 個の module は同じ名前の値を 2 回以上宣言でき、それは衝突ではない *)
              | PValue _ -> claim loc src KQual (x ^ "." ^ y) ("v:" ^ sm ^ "." ^ y) "module"
              | _ -> ())
'''),
('''  let clash_ctors (n : T.newtype') =
    match n.T.nt_rhs with
    | T.NtCtors cs ->
        List.iter
          (fun (c : T.ctor_decl) ->
            match Hashtbl.find_opt seen (KCtor''','''  (* 自分の module の値(pub のないものも含む)と import したクラスのメソッド、
     自分のクラスのメソッドと import した module の公開の値が、同じ修飾名を持つことを拒否する *)
  let clash_qual owner m x =
    match Hashtbl.find_opt seen (KQual, m ^ "." ^ x) with
    | Some (_, _, o) when o = owner -> qualified_clash m x
    | _ -> ()
  in
  let clash_ctors (n : T.newtype') =
    match n.T.nt_rhs with
    | T.NtCtors cs ->
        List.iter
          (fun (c : T.ctor_decl) ->
            match Hashtbl.find_opt seen (KCtor'''),
('''      | T.DClass c -> clash KClass c.T.cls_name
      | T.DModule (_, m, body) ->
          clash KModule m;
''','''      | T.DClass c ->
          clash KClass c.T.cls_name;
          List.iter (fun (v : T.class_val) -> clash_qual "module" c.T.cls_name v.T.cv_name) c.T.cls_vals
      | T.DModule (_, m, body) ->
          clash KModule m;
          List.iter
            (fun ((_, d) as member : T.decl) ->
              at_node member @@ fun () ->
              match d with
              | T.DLet (_, b) -> List.iter (clash_qual "class" m) (pat_var_names b.T.lb_name)
              | T.DLetRec bs ->
                  List.iter (fun ((_, b) : T.let_binding) -> List.iter (clash_qual "class" m) (pat_var_names b.T.lb_name)) bs
              | T.DExtern ex -> clash_qual "class" m ex.T.ex_name
              | _ -> ())
            body;
'''),
('''          syn Decls.unit_classes x o;
          Hashtbl.replace Decls.unit_qualifiers (unit, x) q;
''','''          syn Decls.unit_classes x o;
'''),
('''          Hashtbl.replace Decls.unit_qualifiers (unit, x) sm;
''','''          Hashtbl.replace Decls.unit_modules (unit, x) sm;
'''),
('''                  if y = x then syn Decls.unit_synonyms x o;
                  ctors cs;
                  env
              | _ -> env)
''','''                  if y = x then syn Decls.unit_synonyms x o;
                  (* 修飾名 M.T で引けるのは、公開表に入った型だけである *)
                  syn Decls.unit_synonyms (x ^ "." ^ y) o;
                  ctors cs;
                  env
              | _ -> env)
'''),
])
