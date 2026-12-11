#!/bin/sh
# usage: mk.sh NAME < template ; lines starting with "@X " and "@Y " (adjacent) are swapped in NAMEb.kel
n=$1
awk -v a="${n}a.kel" -v b="${n}b.kel" '
/^@X /{x=substr($0,4); next}
/^@Y /{y=substr($0,4); print x > a; print y > a; print y > b; print x > b; next}
{print > a; print > b}'
