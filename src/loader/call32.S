    .text
    .globl _nx_call_raw
    .def _nx_call_raw; .scl 2; .type 32; .endef
_nx_call_raw:
    pushl %ebp
    movl %esp, %ebp
    pushl %ebx
    pushl %esi
    pushl %edi
    movl 16(%ebp), %esi
    movl 20(%ebp), %ecx
    movl 12(%ebp), %ebx
1:
    cmpl %ebx, %ecx
    jbe 2f
    decl %ecx
    pushl (%esi,%ecx,4)
    jmp 1b
2:
    xorl %ecx, %ecx
    xorl %edx, %edx
    testl %ebx, %ebx
    jz 3f
    movl (%esi), %ecx
    cmpl $2, %ebx
    jb 3f
    movl 4(%esi), %edx
3:
    call *8(%ebp)
    leal -12(%ebp), %esp
    popl %edi
    popl %esi
    popl %ebx
    popl %ebp
    ret

    .globl _nx_call_str28_raw
    .def _nx_call_str28_raw; .scl 2; .type 32; .endef
_nx_call_str28_raw:
    pushl %ebp
    movl %esp, %ebp
    pushl %esi
    pushl %edi
    subl $28, %esp
    movl 16(%ebp), %esi
    movl %esp, %edi
    movl $7, %ecx
    cld
    rep movsl
    movl 12(%ebp), %ecx
    call *8(%ebp)
    leal -8(%ebp), %edx
    subl %esp, %edx
    leal -8(%ebp), %esp
    popl %edi
    popl %esi
    popl %ebp
    ret
