#include "calls.h"
#include <asm/unistd_64.h>
#include <fcntl.h>
#include <sched.h>
#include <sys/socket.h>

bool refuse_calls_of_curl()
{
	static const unsigned refused[] = {
		__NR_execve, __NR_execveat, __NR_fork, __NR_vfork, __NR_memfd_create,
		__NR_kill, __NR_tkill, __NR_tgkill, __NR_rt_sigqueueinfo, __NR_rt_tgsigqueueinfo, __NR_pidfd_send_signal, __NR_pidfd_open, __NR_pidfd_getfd,
		__NR_ptrace, __NR_process_vm_readv, __NR_process_vm_writev, __NR_kcmp, __NR_setpriority, __NR_ioprio_set,
		__NR_sched_setaffinity, __NR_sched_setattr, __NR_sched_setparam, __NR_sched_setscheduler,
		__NR_creat, __NR_openat2, __NR_open_by_handle_at, __NR_truncate, __NR_mknod, __NR_mknodat,
		__NR_unlink, __NR_unlinkat, __NR_rename, __NR_renameat, __NR_renameat2, __NR_mkdir, __NR_mkdirat, __NR_rmdir,
		__NR_link, __NR_linkat, __NR_symlink, __NR_symlinkat,
		__NR_chmod, __NR_fchmod, __NR_fchmodat, __NR_chown, __NR_fchown, __NR_lchown, __NR_fchownat,
		__NR_utime, __NR_utimes, __NR_futimesat, __NR_utimensat,
		__NR_setxattr, __NR_lsetxattr, __NR_fsetxattr, __NR_removexattr, __NR_lremovexattr, __NR_fremovexattr,
		__NR_inotify_add_watch, __NR_fanotify_init, __NR_fanotify_mark,
		__NR_io_uring_setup, __NR_bpf, __NR_perf_event_open, __NR_userfaultfd, __NR_add_key, __NR_request_key, __NR_keyctl,
		__NR_unshare, __NR_setns, __NR_mount, __NR_umount2, __NR_pivot_root, __NR_chroot,
		__NR_fsopen, __NR_fspick, __NR_open_tree, __NR_move_mount, __NR_personality,
		__NR_listen, __NR_accept, __NR_accept4,
		__NR_shmget, __NR_shmat, __NR_shmctl, __NR_msgget, __NR_msgsnd, __NR_msgrcv, __NR_msgctl, __NR_semget, __NR_semop, __NR_semctl,
		__NR_mq_open, __NR_mq_unlink,
	};
	static const unsigned families[] = {AF_INET, AF_INET6, AF_NETLINK};
	const unsigned writing = O_WRONLY | O_RDWR | O_CREAT | O_TRUNC | O_APPEND;
	Calls c(AUDIT_ARCH_X86_64, Calls::YES);
	c.on(Calls::FIRST_UNKNOWN, c.MISSING, BPF_JGE);
	c.on(__NR_clone3, c.MISSING);
	for (unsigned call : refused) c.on(call, c.NO);
	c.on_argument(__NR_clone, 0, BPF_JSET, CLONE_THREAD, c.YES);
	c.on(__NR_clone, c.NO);
	c.on_argument(__NR_open, 1, BPF_JSET, writing, c.NO);
	c.on_argument(__NR_openat, 2, BPF_JSET, writing, c.NO);
	for (unsigned family : families) c.on_argument(__NR_socket, 0, BPF_JEQ, family, c.YES);
	c.on(__NR_socket, c.NO);
	c.on_argument(__NR_prlimit64, 0, BPF_JEQ, 0, c.YES);
	c.on(__NR_prlimit64, c.NO);
	c.refuse_orders(__NR_ioctl);
	c.refuse_signals_of_files(__NR_fcntl);
	return !c.raise();
}
