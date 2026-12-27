CC := gcc
WIN32_CC ?= i686-w64-mingw32-gcc
WIN32_AR ?= i686-w64-mingw32-ar
WINE ?= wine

BUILD := build

NX_NAME ?= $(shell cat VERSION)
NX_VERSION := -DNX_VERSION='"$(NX_NAME)"'
WARN := -Wall -Wextra -Wpedantic -Wshadow -Wconversion -Wno-sign-conversion -Werror
CFLAGS_NATIVE := -std=c99 $(NX_VERSION) -D_XOPEN_SOURCE=700 $(WARN) -O1 -g \
	-fsanitize=address,undefined -fno-omit-frame-pointer -fno-sanitize-recover=all
CFLAGS_WIN32 := -std=c99 $(NX_VERSION) -D_WIN32_WINNT=0x0600 -DWIN32_LEAN_AND_MEAN $(WARN) -O2 \
	-fno-strict-aliasing
LDFLAGS_WIN32 := -Wl,--no-insert-timestamp,--major-os-version=6,--minor-os-version=0,--major-subsystem-version=6,--minor-subsystem-version=0
PROGRAM_DATA := $(BUILD)/win32/about

.DEFAULT_GOAL := all
TEST_TARGETS := test-docs
WIN32_TARGETS :=
include $(sort $(wildcard mk/*.mk))
ifneq ($(GET_TEST),)
WIN32_TARGETS := $(BUILD)/get-test/wsteam.dll
endif

.PHONY: all test win32 clean $(TEST_TARGETS)

all: test win32

test: $(TEST_TARGETS)

test-docs:
	bash tools/check-docs.sh

win32: $(WIN32_TARGETS)

clean:
	rm -rf $(BUILD)
