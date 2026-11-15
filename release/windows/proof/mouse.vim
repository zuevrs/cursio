" A vim script of a proof of Cursio's panes: the mouse of vim is on, and each time the cursor moves its place is written to the file that PROOF_POS names, one line
" for the last place and one for each place since (a click that reaches vim moves its cursor).
set nocompatible
set mouse=a
set ttymouse=sgr
set nowrap
function! Mark()
  call writefile([string(getpos('.')) . ' top ' . line('w0')], $PROOF_POS, 'a')
endfunction
autocmd CursorMoved * call Mark()
call writefile(['start ' . string(getpos('.'))], $PROOF_POS)