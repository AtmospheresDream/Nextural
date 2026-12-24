test-install:
	bash tests/install/test_install.sh

test-install-wine:
	bash tests/install/test_windows.sh

.PHONY: test-install test-install-wine
TEST_TARGETS += test-install
