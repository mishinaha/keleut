(* 1 ドメインで実行した tsvstat の終了後に OCaml のイベントを集計する。
   GC の入れ子は外側の区間に含め、同じ時間を二度足さない。 *)
open Runtime_events

let gc_phase phase =
  let name = runtime_phase_name phase in
  List.exists (fun prefix -> String.starts_with ~prefix name)
    ["minor"; "major"; "compact"]

let () =
  let cursor = create_cursor (Some (Sys.argv.(1), int_of_string Sys.argv.(2))) in
  let stack = ref [] and start = ref 0L and elapsed = ref 0L in
  let minor = ref 0 and slices = ref 0 in
  let runtime_begin domain time phase =
    if domain <> 0 then failwith "複数のドメインがあります";
    if phase = EV_MINOR then incr minor;
    if phase = EV_MAJOR_SLICE then incr slices;
    if gc_phase phase then (
      if !stack = [] then start := Timestamp.to_int64 time;
      stack := phase :: !stack)
  in
  let runtime_end _ time phase =
    if gc_phase phase then
      match !stack with
      | p :: tail when p = phase ->
          stack := tail;
          if tail = [] then
            elapsed := Int64.add !elapsed (Int64.sub (Timestamp.to_int64 time) !start)
      | _ -> failwith "GC のイベントの対応が取れません"
  in
  let lost_events _ _ = failwith "GC のイベントが上書きされました" in
  let callbacks = Callbacks.create ~runtime_begin ~runtime_end ~lost_events () in
  while read_poll cursor callbacks None > 0 do () done;
  free_cursor cursor;
  if !stack <> [] then failwith "GC の終了イベントがありません";
  Printf.printf "{\"minor\":%d,\"major_slices\":%d,\"gc_ns\":%Ld}\n" !minor !slices !elapsed
