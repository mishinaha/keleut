標準出力に書くバイト列と、出力エラーの扱い(IRSpec 9.7 節)のテストである。
文字列は UTF-8 で、Console.write は文字列のバイトをそのまま書く。

NUL と 3 バイト、4 バイトの文字をそのまま書く。

  $ cat > nul.kel <<'EOF'
  > echo("a\u0000b\U0001F600")
  > echo(__string_sub("Xあ", 1, 3))
  > echo(__string_sub("あ", 3, 0))
  > echo("\n")
  > EOF
  $ keleut run nul.kel | od -An -tx1
   61 00 62 f0 9f 98 80 e3 81 82 0a

1 MiB を超える文字列を、バッファのサイズ(64 KiB)をまたいで書く。
読み取る側のプロセスが 1 秒遅れて読み始めるパイプでも、バイト列は欠けない(期待出力は Diktor と同じ):

  $ cat > big.kel <<'EOF'
  > let rec dbl(s: String, n: Int32): String = if n == 0 then s else dbl(s + s, n - 1)
  > let s = dbl("0123456789abcdef", 17)
  > echoln(show(__string_length(s)))
  > echo(s)
  > echo(s)
  > echoln("")
  > EOF
  $ keleut run big.kel | wc -c
  4194313
  $ keleut run big.kel | (sleep 1; cat) | cksum
  3609452285 4194313

非ブロッキングのパイプがいっぱいになると、書き込みは EAGAIN で失敗する。
keleut は少し待ってから再試行するので、バイト列は欠けず、終了コードは 0 である。
Diktor は起動時に O_NONBLOCK を外すので、同じく欠けずに書く:

  $ cat > nb.py <<'EOF'
  > import fcntl, os, subprocess, sys, time
  > r, w = os.pipe()
  > fcntl.fcntl(w, fcntl.F_SETFL, fcntl.fcntl(w, fcntl.F_GETFL) | os.O_NONBLOCK)
  > p = subprocess.Popen(sys.argv[1:], stdout=w)
  > os.close(w)
  > time.sleep(1)
  > n = 0
  > while True:
  >     b = os.read(r, 65536)
  >     if not b:
  >         break
  >     n += len(b)
  > print(p.wait(), n)
  > EOF
  $ python3 nb.py keleut run big.kel
  0 4194313

書き込めない標準出力(/dev/full)では、最初の出力エラーで終了コード 74 で終了する。
小さな出力は、終了前の flush で失敗する(期待出力は Diktor と同じで、診断の先頭のプログラム名だけが違う):

  $ printf 'echoln("hello")\n' > hello.kel
  $ keleut run hello.kel > /dev/full
  keleut: 標準出力に書き出せません: No space left on device
  [74]

バッファがいっぱいになった時点の flush が失敗すれば、プログラムはそこで終了する:

  $ keleut run big.kel > /dev/full
  keleut: 標準出力に書き出せません: No space left on device
  [74]

閉じた標準出力(>&-)でも、最初の出力エラーで終了コード 74 で終了する。
小さな出力は終了前の flush で、大きな出力はバッファがいっぱいになった時点の flush で失敗する(期待出力は Diktor と同じで、診断の先頭のプログラム名だけが違う):

  $ keleut run hello.kel >&-
  keleut: 標準出力に書き出せません: Bad file descriptor
  [74]
  $ keleut run big.kel >&-
  keleut: 標準出力に書き出せません: Bad file descriptor
  [74]

何も書かないプログラムは、閉じた標準出力でも終了コード 0 で終了する(Diktor と同じ):

  $ printf 'let x = 1\n' > quiet.kel
  $ keleut run quiet.kel >&-

実行時エラーで終了するときは、flush の失敗を無視して、実行時エラーの終了コード 3 で終了する(Diktor と同じ):

  $ printf 'echoln("hello")\necholn(show(1 / 0))\n' > m74.kel
  $ keleut run m74.kel > /dev/full
  実行時エラー: ゼロ除算です
  [3]

標準エラーにも書けないときは、診断を出さずに同じ終了コードで終了する:

  $ keleut run m74.kel > /dev/null 2> /dev/full
  [3]

出力エラーの種類によらず、OS のエラーメッセージを診断に書いて終了コード 74 で終了する。
接続していない AF_INET の SOCK_DGRAM のソケットと、接続していない AF_UNIX の SOCK_STREAM のソケットを標準出力にする(期待出力は Diktor と同じで、診断の先頭のプログラム名だけが違う):

  $ cat > sock.py <<'EOF'
  > import socket, subprocess, sys
  > kinds = {"inet-dgram": (socket.AF_INET, socket.SOCK_DGRAM), "unix-stream": (socket.AF_UNIX, socket.SOCK_STREAM)}
  > s = socket.socket(*kinds[sys.argv[1]])
  > print(subprocess.run(sys.argv[2:], stdout=s.fileno()).returncode)
  > EOF
  $ python3 sock.py inet-dgram keleut run hello.kel
  keleut: 標準出力に書き出せません: Destination address required
  74
  $ python3 sock.py unix-stream keleut run hello.kel
  keleut: 標準出力に書き出せません: Transport endpoint is not connected
  74

文字境界を外れた切り出しは、その前の出力を残して失敗する。

  $ cat > cut.kel <<'EOF'
  > echoln("before")
  > echo(__string_sub("あ", 0, 1))
  > EOF
  $ keleut run cut.kel
  before
  実行時エラー: __string_sub: UTF-8 の文字の途中です
  [3]
