#!/bin/bash
printf '\e[1mLumora\e[0m 터미널 테스트 — 한글 넓은 글자 OK\n'
for i in 0 1 2 3 4 5 6 7; do printf "\e[4${i}m  \e[0m"; done; echo
for i in 0 1 2 3 4 5 6 7; do printf "\e[10${i}m  \e[0m"; done; echo
for r in $(seq 0 5 255); do printf "\e[48;2;%d;%d;%dm \e[0m" $r $((255-r)) 128; done; echo
printf '\e[1;31m굵은빨강\e[0m \e[3;32m기울임초록\e[0m \e[4;34m밑줄파랑\e[0m \e[9m취소선\e[0m \e[7m반전\e[0m\n'
echo '┌──────┬──────┐'
echo '│ 상자 │ 그림 │'
echo '└──────┴──────┘'
echo '▁▂▃▄▅▆▇█ ░▒▓'
