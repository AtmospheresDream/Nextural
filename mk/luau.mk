LUAU_DIR := third_party/luau
LUAU_CXX ?= g++
WIN32_CXX ?= i686-w64-mingw32-g++
WIN32_OBJDUMP ?= i686-w64-mingw32-objdump

LUAU_SRC := $(sort $(wildcard $(LUAU_DIR)/Common/src/*.cpp $(LUAU_DIR)/Ast/src/*.cpp \
	$(LUAU_DIR)/Bytecode/src/*.cpp $(LUAU_DIR)/Compiler/src/*.cpp $(LUAU_DIR)/VM/src/*.cpp))
LUAU_INC := -I$(LUAU_DIR)/Common/include -I$(LUAU_DIR)/Ast/include \
	-I$(LUAU_DIR)/Bytecode/include -I$(LUAU_DIR)/Compiler/include \
	-I$(LUAU_DIR)/VM/include -I$(LUAU_DIR)/VM/src
LUAU_DEFS := -DLUA_USE_LONGJMP=1 '-DLUA_API=extern "C"' '-DLUACODE_API=extern "C"'
LUAU_CXXFLAGS_NATIVE := -std=c++17 -O1 -g -fsanitize=address,undefined -fno-omit-frame-pointer \
	-fno-sanitize-recover=all -w -MMD -MP $(LUAU_DEFS) $(LUAU_INC)
LUAU_CXXFLAGS_WIN32 := -std=c++17 -O2 -DNDEBUG -fno-math-errno -msse2 -mfpmath=sse -w -MMD -MP \
	$(LUAU_DEFS) $(LUAU_INC)

NXLUAU_SRC := $(sort $(wildcard src/luau/*.c))
NXLUAU_HDR := $(wildcard src/luau/*.h) src/vfs/nx_vfs.h src/common/nx_sha256.h
NXLUAU_SHARED := src/common/sha256.c
LUAU_RUST_NATIVE := $(abspath $(BUILD))/rust/release/libnxparse.a
LUAU_RUST_WIN32 := $(abspath $(BUILD))/rust/i686-pc-windows-gnu/release/libnxparse.a
NXLUAU_INC := -Isrc/luau -Isrc/common -Isrc/vfs -I$(LUAU_DIR)/VM/include \
	-I$(LUAU_DIR)/Compiler/include -DLUA_USE_LONGJMP=1
NXLUAU_TEST := tests/luau/test_luau.c

LUAU_NATIVE_OBJ := $(patsubst $(LUAU_DIR)/%.cpp,$(BUILD)/luau/vendor/%.o,$(LUAU_SRC))
LUAU_WIN32_OBJ := $(patsubst $(LUAU_DIR)/%.cpp,$(BUILD)/win32/luau/vendor/%.o,$(LUAU_SRC))
NXLUAU_NATIVE_OBJ := $(patsubst src/%.c,$(BUILD)/luau/host/%.o,$(NXLUAU_SRC) $(NXLUAU_SHARED))
NXLUAU_WIN32_OBJ := $(patsubst src/%.c,$(BUILD)/win32/luau/host/%.o,$(NXLUAU_SRC))
NXLUAU_WIN32_SHARED := $(patsubst src/%.c,$(BUILD)/win32/luau/host/%.o,$(NXLUAU_SHARED))

LUAU_WIN32_LIBS := $(BUILD)/win32/luau/libnxluau.a $(BUILD)/win32/luau/libluau.a
LUAU_WIN32_LDFLAGS := -static-libgcc -static-libstdc++

LUAU_HOOKED_NATIVE := $(BUILD)/luau/vendor/VM/src/lvmutils.o $(BUILD)/luau/vendor/VM/src/lobject.o
LUAU_HOOKED_WIN32 := $(BUILD)/win32/luau/vendor/VM/src/lvmutils.o $(BUILD)/win32/luau/vendor/VM/src/lobject.o
$(LUAU_HOOKED_NATIVE): LUAU_CXXFLAGS_NATIVE += -DNX_VM_BUILD -include src/luau/nx_vm.h
$(LUAU_HOOKED_WIN32): LUAU_CXXFLAGS_WIN32 += -DNX_VM_BUILD -include src/luau/nx_vm.h
LUAU_LOOKUP_NATIVE := $(filter $(BUILD)/luau/vendor/Ast/% $(BUILD)/luau/vendor/Bytecode/% \
	$(BUILD)/luau/vendor/Compiler/%,$(LUAU_NATIVE_OBJ))
LUAU_LOOKUP_WIN32 := $(filter $(BUILD)/win32/luau/vendor/Ast/% $(BUILD)/win32/luau/vendor/Bytecode/% \
	$(BUILD)/win32/luau/vendor/Compiler/%,$(LUAU_WIN32_OBJ))
$(LUAU_LOOKUP_NATIVE): LUAU_CXXFLAGS_NATIVE += -include src/luau/nx_lookup.h
$(LUAU_LOOKUP_WIN32): LUAU_CXXFLAGS_WIN32 += -include src/luau/nx_lookup.h
$(LUAU_LOOKUP_NATIVE) $(LUAU_LOOKUP_WIN32): mk/luau.mk src/luau/nx_lookup.h
LUAU_STRINGS_NATIVE := $(BUILD)/luau/vendor/VM/src/lstring.o
LUAU_STRINGS_WIN32 := $(BUILD)/win32/luau/vendor/VM/src/lstring.o
LUAU_CALLS := $(LUAU_DIR)/VM/src/lapi.cpp $(LUAU_DIR)/VM/src/ltablib.cpp
LUAU_WALKS := $(LUAU_DIR)/VM/src/lvmutils.cpp $(LUAU_DIR)/VM/src/lvmexecute.cpp $(LUAU_DIR)/VM/src/lbuiltins.cpp
LUAU_CHECKED_NATIVE := $(patsubst $(LUAU_DIR)/%.cpp,$(BUILD)/luau/vendor/%.o,$(LUAU_CALLS))
LUAU_CHECKED_WIN32 := $(patsubst $(LUAU_DIR)/%.cpp,$(BUILD)/win32/luau/vendor/%.o,$(LUAU_CALLS))
LUAU_WALKED_NATIVE := $(patsubst $(LUAU_DIR)/%.cpp,$(BUILD)/luau/vendor/%.o,$(LUAU_WALKS))
LUAU_WALKED_WIN32 := $(patsubst $(LUAU_DIR)/%.cpp,$(BUILD)/win32/luau/vendor/%.o,$(LUAU_WALKS))
$(LUAU_CHECKED_NATIVE): LUAU_CXXFLAGS_NATIVE += -DNX_VM_CALLS -include src/luau/nx_vm.h
$(LUAU_CHECKED_WIN32): LUAU_CXXFLAGS_WIN32 += -DNX_VM_CALLS -include src/luau/nx_vm.h
$(LUAU_WALKED_NATIVE): LUAU_CXXFLAGS_NATIVE += -DNX_VM_WALKS -include src/luau/nx_vm.h
$(LUAU_WALKED_WIN32): LUAU_CXXFLAGS_WIN32 += -DNX_VM_WALKS -include src/luau/nx_vm.h
$(LUAU_CHECKED_NATIVE) $(LUAU_CHECKED_WIN32) $(LUAU_WALKED_NATIVE) $(LUAU_WALKED_WIN32): mk/luau.mk src/luau/nx_vm.h
LUAU_TABLES_NATIVE := $(BUILD)/luau/vendor/VM/src/ltable.o
LUAU_TABLES_WIN32 := $(BUILD)/win32/luau/vendor/VM/src/ltable.o
$(LUAU_STRINGS_NATIVE): LUAU_CXXFLAGS_NATIVE += -DNX_VM_STRINGS -include src/luau/nx_vm.h
$(LUAU_STRINGS_WIN32): LUAU_CXXFLAGS_WIN32 += -DNX_VM_STRINGS -include src/luau/nx_vm.h
$(LUAU_TABLES_NATIVE): LUAU_CXXFLAGS_NATIVE += -DNX_VM_TABLES -include src/luau/nx_vm.h
$(LUAU_TABLES_WIN32): LUAU_CXXFLAGS_WIN32 += -DNX_VM_TABLES -include src/luau/nx_vm.h
$(LUAU_HOOKED_NATIVE) $(LUAU_HOOKED_WIN32) $(LUAU_STRINGS_NATIVE) $(LUAU_STRINGS_WIN32) \
	$(LUAU_TABLES_NATIVE) $(LUAU_TABLES_WIN32): mk/luau.mk src/luau/nx_vm.h

$(BUILD)/luau/vendor/%.o: $(LUAU_DIR)/%.cpp
	@mkdir -p $(dir $@)
	nice -n 10 $(LUAU_CXX) $(LUAU_CXXFLAGS_NATIVE) -c -o $@ $<

$(BUILD)/win32/luau/vendor/%.o: $(LUAU_DIR)/%.cpp
	@mkdir -p $(dir $@)
	nice -n 10 $(WIN32_CXX) $(LUAU_CXXFLAGS_WIN32) -c -o $@ $<

$(BUILD)/luau/host/%.o: src/%.c $(NXLUAU_HDR)
	@mkdir -p $(dir $@)
	$(CC) $(CFLAGS_NATIVE) $(NXLUAU_INC) -c -o $@ $<

$(BUILD)/win32/luau/host/%.o: src/%.c $(NXLUAU_HDR)
	@mkdir -p $(dir $@)
	$(WIN32_CC) $(CFLAGS_WIN32) -msse2 -mfpmath=sse $(NXLUAU_INC) -c -o $@ $<

$(BUILD)/luau/libluau.a: $(LUAU_NATIVE_OBJ)
	rm -f $@
	ar rcs $@ $^

$(BUILD)/win32/luau/libluau.a: $(LUAU_WIN32_OBJ)
	rm -f $@
	$(WIN32_AR) rcs $@ $^

$(BUILD)/win32/luau/libnxluau.a: $(NXLUAU_WIN32_OBJ)
	rm -f $@
	$(WIN32_AR) rcs $@ $^

$(BUILD)/luau/luau_test: $(NXLUAU_TEST) tests/luau/horde.inc $(NXLUAU_NATIVE_OBJ) $(BUILD)/luau/libluau.a $(NXLUAU_HDR) \
		$(LUAU_RUST_NATIVE)
	$(CC) $(CFLAGS_NATIVE) $(NXLUAU_INC) -c -o $(BUILD)/luau/test_luau.o $(NXLUAU_TEST)
	$(LUAU_CXX) -fsanitize=address,undefined -o $@ $(BUILD)/luau/test_luau.o \
		$(NXLUAU_NATIVE_OBJ) $(BUILD)/luau/libluau.a $(RUST_NATIVE_LDLIBS) -lm

$(BUILD)/win32/luau/luau_test.exe: $(NXLUAU_TEST) tests/luau/horde.inc $(LUAU_WIN32_LIBS) $(NXLUAU_WIN32_SHARED) $(NXLUAU_HDR) \
		$(LUAU_RUST_WIN32)
	$(WIN32_CC) $(CFLAGS_WIN32) -msse2 -mfpmath=sse $(NXLUAU_INC) -c \
		-o $(BUILD)/win32/luau/test_luau.o $(NXLUAU_TEST)
	$(WIN32_CXX) -static $(LUAU_WIN32_LDFLAGS) -Wl,--stack,1048576 -o $@ \
		$(BUILD)/win32/luau/test_luau.o $(LUAU_WIN32_LIBS) $(NXLUAU_WIN32_SHARED) $(RUST_WIN32_LDLIBS)
	@bad=$$($(WIN32_OBJDUMP) -p $@ | sed -n 's/^[[:space:]]*DLL Name: //p' | \
		grep -iE '^(libstdc|libgcc|libwinpthread)'); \
	if [ -n "$$bad" ]; then echo "runtime DLL imports not allowed: $$bad"; rm -f $@; exit 1; fi

test-luau: $(BUILD)/luau/luau_test
	$(BUILD)/luau/luau_test

test-wine-luau: $(BUILD)/win32/luau/luau_test.exe
	rm -rf $(BUILD)/luau/wineprefix
	env -u SESSION_MANAGER -u DESKTOP_AUTOSTART_ID -u DISPLAY -u WAYLAND_DISPLAY \
		WINEPREFIX=$(abspath $(BUILD)/luau/wineprefix) WINEDEBUG=-all \
		WINEDLLOVERRIDES="mscoree,mshtml=" \
		timeout 600 nice -n 10 $(WINE) $(BUILD)/win32/luau/luau_test.exe; \
	status=$$?; \
	rm -rf $(BUILD)/luau/wineprefix; \
	exit $$status

.PHONY: test-luau test-wine-luau

-include $(LUAU_NATIVE_OBJ:.o=.d) $(LUAU_WIN32_OBJ:.o=.d)

TEST_TARGETS += test-luau
WIN32_TARGETS += $(LUAU_WIN32_LIBS) $(BUILD)/win32/luau/luau_test.exe
