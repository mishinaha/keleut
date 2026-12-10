#directory "+compiler-libs";;
#load "ocamlcommon.cma";;
let () =
  for i = 1 to Array.length Sys.argv - 1 do
    let f = Sys.argv.(i) in
    let ic = open_in_bin f in
    let lb = Lexing.from_channel ic in
    Lexing.set_filename lb f;
    Lexer.init ();
    let n = ref 0 in
    (try
      let rec go () =
        match Lexer.token lb with
        | Parser.EOF -> ()
        | Parser.LIDENT "effect" -> incr n; Printf.printf "%s:%d: LIDENT effect\n" f lb.Lexing.lex_curr_p.Lexing.pos_lnum; go ()
        | Parser.LABEL "effect" | Parser.OPTLABEL "effect" -> incr n; Printf.printf "%s:%d: LABEL effect\n" f lb.Lexing.lex_curr_p.Lexing.pos_lnum; go ()
        | _ -> go ()
      in go ()
    with e -> Printf.printf "%s: LEX ERROR at line %d: %s\n" f lb.Lexing.lex_curr_p.Lexing.pos_lnum (Printexc.to_string e));
    Printf.printf "%s: %d\n" f !n;
    close_in ic
  done
