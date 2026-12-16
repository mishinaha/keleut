(* 試作の lib/exhaust.ml と lib/lexer.ml から、キーの関数と字句の関数をそのまま写して確かめる。試作を変えたら写し直す *)
type num_suffix = NsInt of int | NsUInt of int | NsFloat of int
type number = { n_text : string; n_is_float : bool; n_suffix : num_suffix option; n_suffix_text : string }
let parse_number text =
  let len = String.length text in
  let has_radix_prefix = len >= 2 && text.[0] = '0' && (match text.[1] with 'x' | 'o' | 'b' -> true | _ -> false) in
  (* 接尾辞の開始位置。基数接頭辞つきは i/u だけ(16 進の f は数字)、10 進は i/u/f *)
  let suffix_at =
    let is_suffix_char c = c = 'i' || c = 'u' || (c = 'f' && not has_radix_prefix) in
    let rec find i = if i >= len then None else if is_suffix_char text.[i] then Some i else find (i + 1) in
    find (if has_radix_prefix then 2 else 0)
  in
  let lexically_float body =
    (not has_radix_prefix) && String.exists (fun c -> c = '.' || c = 'e' || c = 'E') body
  in
  match suffix_at with
  | None -> { n_text = text; n_is_float = lexically_float text; n_suffix = None; n_suffix_text = "" }
  | Some i ->
      let body = String.sub text 0 i in
      let raw = String.sub text i (len - i) in
      (* 解釈できない幅は -1 に置き換え、判定を第11章の number_ty に任せる。number_ty は、本体が小数で
         接尾辞が整数なら型エラーにし、そうでなければ言語にない接尾辞の型エラーにする。幅の正規表現は
         Plus digit なので負の幅はソースに書けず、-1 はソースに書けるどの幅とも衝突しない番兵になる。
         先頭に 0 を置いた幅(i032)も -1 にする。意味を持つ接尾辞の表記は i32、i64、f64 の
         3 つだけで(LangSpec §4.2)、同じ値に読める別の表記は受理しない *)
      let digits = String.sub text (i + 1) (len - i - 1) in
      let width =
        if String.length digits > 1 && digits.[0] = '0' then -1
        else match int_of_string_opt digits with Some w -> w | None -> -1
      in
      let suffix = match text.[i] with 'i' -> NsInt width | 'u' -> NsUInt width | _ -> NsFloat width in
      let is_float = match suffix with NsFloat _ -> true | _ -> lexically_float body in
      { n_text = body; n_is_float = is_float; n_suffix = Some suffix; n_suffix_text = raw }

type num_key = KInt of int32 option * int64 option | KFloat of float option
let norm_num (n : number) =
  if n.n_is_float then KFloat (float_of_string_opt n.n_text)
  else KInt (Int32.of_string_opt n.n_text, Int64.of_string_opt n.n_text)

let may_match i keys =
  List.exists
    (function
      | KInt (a, b) -> a = Some (Int32.of_int i) || b = Some (Int64.of_int i)
      | KFloat f -> f = Some (float_of_int i))
    keys


let lit s =
  if s.[0] = '-' then let n = parse_number (String.sub s 1 (String.length s - 1)) in norm_num { n with n_text = "-" ^ n.n_text }
  else norm_num (parse_number s)
let show = function
  | KInt (a, b) -> let f g = function Some v -> g v | None -> "X" in "I|" ^ f Int32.to_string a ^ "|" ^ f Int64.to_string b
  | KFloat f -> "F|" ^ (match f with Some v -> Printf.sprintf "%.17g" v | None -> "X")
let () = List.iter (fun s -> Printf.printf "%-40s %s\n" s (show (lit s))) (List.tl (Array.to_list Sys.argv))
let rec fresh i ks = if may_match i ks then fresh (i + 1) ks else i
let c want ss = let got = fresh 0 (List.map lit ss) in Printf.printf "%s fresh [%s] = %d\n" (if got = want then "ok" else "NG") (String.concat "; " ss) got
let e want a b = Printf.printf "%s %s = %s は %b\n" (if (lit a = lit b) = want && (compare (lit a) (lit b) = 0) = want then "ok" else "NG") a b (lit a = lit b)
let () =
  c 1 ["0b0"]; c 1 ["0o0"]; c 1 ["-0b0"]; c 1 ["0f64"]; c 1 ["-0f64"]; c 2 ["0.0"; "1f64"]; c 2 ["0"; "0b1"];
  c 4 ["0"; "1"; "2"; "0b11"]; c 2 ["0"; "-0xFFFFFFFF"]; c 2 ["0"; "-0xFFFFFFFFFFFFFFFF"]; c 0 ["0x1f64"]; c 0 ["1e400"]; c 0 ["4294967295"];
  e true "0b0" "0"; e true "0b11" "3"; e true "1.0" "1f64"; e true "0.0" "-0f64"; e true "0x1f64" "8036"; e true "1e999" "1e1000";
  e true "9007199254740993f64" "9007199254740992f64"; e true "0xFFFFFFFF" "0o37777777777"; e true "0b0i64" "0i64";
  e false "0xFFFFFFFF" "-1"; e false "4294967295" "0xFFFFFFFF"; e false "0xFFFFFFFFFFFFFFFF" "-1"; e false "0x7FFFFFFFFFFFFFFF" "-1";
  e false "9007199254740993" "9007199254740992"; e false "0.1" "0.10000000000000002"; e false "5e-324" "0.0"; e false "0x1f64" "1f64"
