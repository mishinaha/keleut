#!/bin/sh
# usage: mk.sh NAME  ; reads 4 parts separated by lines "----" from stdin: PRE, X, Y, POST
cd "$(dirname "$0")"
n=$1
awk -v n="$n" 'BEGIN{p=0} /^----$/{p++; next} {part[p]=part[p] $0 "\n"} END{
  printf "%s%s%s%s", part[0], part[1], part[2], part[3] > (n "a.kel");
  printf "%s%s%s%s", part[0], part[2], part[1], part[3] > (n "b.kel");
}'
