STARTER := $(BUILD)/win32/starter/wsteam.dll
STARTER_TEST := $(addprefix $(BUILD)/win32/starter/,old.dll new.dll crash.dll)
STARTER_LINK = $(WIN32_CC) $(CFLAGS_WIN32) -mincoming-stack-boundary=2 -shared $(LDFLAGS_LOADER_W32)

$(STARTER): src/starter/starter.c src/common/sha256.c src/common/nx_sha256.h src/loader/wsteam.def mk/starter.mk
	@mkdir -p $(dir $@)
	$(STARTER_LINK) -Isrc/common -o $@ $(filter %.c %.def,$^)

$(LOADER_W32)/wsteam.dll $(BUILD)/get-test/wsteam.dll: | $(STARTER)

$(BUILD)/win32/starter/old.dll: STAND_IN := -DNUMBER=21
$(BUILD)/win32/starter/new.dll: STAND_IN := -DNUMBER=31
$(BUILD)/win32/starter/crash.dll: STAND_IN := -DNUMBER=41 -DCRASHES
$(STARTER_TEST): tests/starter/stand_in.c src/loader/wsteam.def mk/starter.mk
	@mkdir -p $(dir $@)
	$(STARTER_LINK) $(STAND_IN) -o $@ $(filter %.c %.def,$^)

.PHONY: test-starter test-starter-wine
test-starter: $(STARTER)
	@test $$(stat -c %s $<) -gt 1000000 || { echo "the starter is too small, installers up to 1.0.2 take it for the file of the game"; exit 1; }
	@grep -qaF 'nextural start-up' $< || { echo "installers up to 1.0.2 do not recognise the starter"; exit 1; }
	@i686-w64-mingw32-objdump -p $< | awk '/DLL Name:/ {dll = tolower($$3); if (dll != "kernel32.dll" && dll != "msvcrt.dll") print dll} \
	    NF == 3 && $$1 ~ /^[0-9a-f]+$$/ && $$2 ~ /^[0-9]+$$/ {print $$3}' > $(BUILD)/starter-imports.txt
	@test -s $(BUILD)/starter-imports.txt; missing=; while read -r name; do \
	    grep -qE "[(\"]$$name[)\",]" foehn/src/*.cpp foehn/src/*.inc || missing="$$missing $$name"; done < $(BUILD)/starter-imports.txt; \
	    [ -z "$$missing" ] || { echo "the starter calls what it must not need or what Foehn does not have:$$missing"; exit 1; }

$(BUILD)/win32/starter/cut.exe: tests/starter/cut.c $(BUILD)/win32/get/place.o $(BUILD)/win32/libnxvfs.a $(GET_HDR) $(WIN32_OBJS_COMMON) $(RUST_WIN32_LIB) mk/starter.mk
	@mkdir -p $(dir $@)
	$(WIN32_CC) $(CFLAGS_WIN32) -Isrc/common -Wl,--wrap=nx_get_register_io $(LDFLAGS_LOADER_W32) -o $@ $< $(BUILD)/win32/get/place.o \
	    $(WIN32_OBJS_COMMON) $(BUILD)/win32/libnxvfs.a $(RUST_WIN32_LDLIBS)

test-starter-wine: test-starter $(STARTER_TEST) $(LOADER_W32)/fake_orig.dll $(ACCEPT_WIN32)
	bash tests/starter/test_starter.sh $(abspath $(BUILD))

TEST_TARGETS += test-starter
WIN32_TARGETS += $(STARTER) $(STARTER_TEST) $(BUILD)/win32/starter/cut.exe
