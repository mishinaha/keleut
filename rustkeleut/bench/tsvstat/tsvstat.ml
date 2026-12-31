(* examples/tsvstat.kel と同じ入力を集計する OCaml 版。 *)

let usage = "usage: tsvstat [-h | --help] < input.tsv"

let fail code text =
  prerr_endline text;
  exit code

(* LF の直前だけ CR を取り除く。改行を伴わない最後の CR は値に含める。 *)
let iter_lines f =
  let buf = Bytes.create 65536 in
  let carry = Buffer.create 128 in
  let number = ref 1 in
  let rec fill () =
    let len =
      try input stdin buf 0 (Bytes.length buf)
      with Sys_error _ ->
        fail 74 (Printf.sprintf "tsvstat: %d 行目で標準入力を読めません" !number)
    in
    if len > 0 then scan len 0
    else if Buffer.length carry <> 0 then f !number (Buffer.contents carry)
  and scan len start =
    if start = len then fill ()
    else
      match Bytes.index_from_opt buf start '\n' with
      | Some stop when stop < len ->
          let line =
            if Buffer.length carry = 0 then Bytes.sub_string buf start (stop - start)
            else (
              Buffer.add_subbytes carry buf start (stop - start);
              let line = Buffer.contents carry in
              Buffer.clear carry;
              line)
          in
          let line =
            if String.ends_with ~suffix:"\r" line then
              String.sub line 0 (String.length line - 1)
            else line
          in
          f !number line;
          incr number;
          scan len (stop + 1)
      | _ ->
          Buffer.add_subbytes carry buf start (len - start);
          fill ()
  in
  fill ()

let decode line s i =
  let d = String.get_utf_8_uchar s i in
  if not (Uchar.utf_decode_is_valid d) then
    fail 65 (Printf.sprintf "tsvstat: %d 行目のバイト位置 %d で UTF-8 が不正です" line i);
  d

let validate line s =
  let rec loop i =
    if i < String.length s then loop (i + Uchar.utf_decode_length (decode line s i))
  in
  loop 0

let strip_prefix prefix s =
  let n = String.length prefix in
  if String.starts_with ~prefix s then String.sub s n (String.length s - n) else s

let display_name s =
  let buf = Buffer.create (String.length s) in
  let rec loop i =
    if i < String.length s then (
      let d = decode 1 s i in
      let n = Uchar.utf_decode_length d in
      let code = Uchar.to_int (Uchar.utf_decode_uchar d) in
      (if code = 92 then Buffer.add_string buf "\\\\"
       else if code < 32 || (code >= 127 && code < 160) then
         Printf.bprintf buf "\\x%02X" code
       else Buffer.add_substring buf s i n);
      loop (i + n))
  in
  loop 0;
  Buffer.contents buf

(* UTF-8 は行全体で検査した。継続バイト以外を数える。 *)
let chars s =
  let rec loop i n =
    if i = String.length s then n
    else loop (i + 1) (if Char.code s.[i] land 0xc0 = 0x80 then n else n + 1)
  in
  loop 0 0

(* Int64.of_string_opt が許す区切りの _ や基数指定を除く。 *)
let integer s =
  let start = if s.[0] = '+' || s.[0] = '-' then 1 else 0 in
  let rec decimal i =
    i = String.length s || (s.[i] >= '0' && s.[i] <= '9' && decimal (i + 1))
  in
  if start < String.length s && decimal start then Int64.of_string_opt s else None

type column = {
  mutable count : int;
  mutable shortest : int;
  mutable longest : int;
  mutable integers : int;
  mutable total : int64 option;
}

let empty () = { count = 0; shortest = 0; longest = 0; integers = 0; total = Some 0L }

let add col s =
  if s <> "" then (
    let n = chars s in
    if col.count = 0 || n < col.shortest then col.shortest <- n;
    col.longest <- max n col.longest;
    col.count <- col.count + 1;
    match integer s with
    | None -> ()
    | Some x ->
        col.integers <- col.integers + 1;
        match col.total with
        | None -> ()
        | Some sum ->
            col.total <-
              if (x > 0L && sum > Int64.sub Int64.max_int x)
                 || (x < 0L && sum < Int64.sub Int64.min_int x)
              then None else Some (Int64.add sum x))

let print_column valid (name, col) =
  Printf.printf "%s\t%d\t%d\t" (display_name name) (valid - col.count) col.count;
  if col.count = 0 then print_endline "-\t-\t-\t-"
  else (
    Printf.printf "%d\t%d\t%d/%d\t" col.shortest col.longest col.integers col.count;
    match col.total with
    | None -> print_endline "overflow"
    | Some _ when col.integers = 0 -> print_endline "-"
    | Some n -> Printf.printf "%Ld\n" n)

let report () =
  let columns = ref [||] in
  let rows = ref 0 and bad = ref 0 and first = ref None in
  iter_lines (fun line s ->
      validate line s;
      if line = 1 then (
        let header = s |> strip_prefix "\xef\xbb\xbf" |> strip_prefix "# " in
        columns := String.split_on_char '\t' header
                   |> List.map (fun name -> name, empty ()) |> Array.of_list)
      else (
        incr rows;
        let fields = String.split_on_char '\t' s in
        let width = List.length fields in
        if width <> Array.length !columns then (
          if !bad = 0 then first := Some (line, width);
          incr bad)
        else List.iteri (fun i field -> add (snd !columns.(i)) field) fields));
  Printf.printf "Rows\t%d\nColumns\t%d\nMalformed rows\t%d\n"
    !rows (Array.length !columns) !bad;
  Option.iter (fun (line, width) ->
      Printf.printf "First malformed line\t%d\nFields on that line\t%d\n" line width) !first;
  print_string "\nColumn\tEmpty\tNon-empty\tMin chars\tMax chars\tIntegers\tSum\n";
  Array.iter (print_column (!rows - !bad)) !columns

let () =
  Sys.set_signal Sys.sigpipe Sys.Signal_ignore;
  try
    (match Sys.argv with
     | [| _ |] -> report ()
     | [| _; ("-h" | "--help") |] ->
         Printf.printf "%s\n標準入力の UTF-8 の TSV を読み、先頭行を列名として列ごとに集計します。\n" usage
     | _ -> fail 64 usage);
    flush stdout
  with Sys_error _ -> exit 74
