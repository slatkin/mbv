BINARY     := mbv
# The AUR layout: the binaries resolve /usr/share/mbv and /etc/mbv at runtime,
# so PREFIX stays /usr. DESTDIR stages the tree, as makepkg's $pkgdir does.
PREFIX     ?= /usr
MBVD_HOST  ?= music.local
TAILWINDCSS ?= tailwindcss

.PHONY: all build install install-mbvd uninstall clean clean-dev gui-css android-apk android-emu-apk android-emu-install android-emu-run android-tv-run check-code-file-lines test-check-code-file-lines dev dev-release checks format format-check editorconfig docs-links test run ast audit build-release test-release feature-matrix release release-preflight release-tag

all: build

# Never run make under sudo. Make as root rebuilds the whole tree as root, and
# root's cargo cannot use the build user's sccache (it cannot read /root), so
# every rustc spawn fails with EACCES. The copies in `install` ask for the
# password themselves, and only when they write outside DESTDIR.
ifneq ($(SUDO_USER),)
$(error Run make as yourself; it uses sudo only for the final file copies)
endif

# Make passes a command-line DESTDIR down through MAKEFLAGS; OpenSSL's vendored
# build reads it and installs its libs into the staging tree, where openssl-sys
# cannot find them.
CARGO   = env -u DESTDIR -u MAKEFLAGS -u MAKEOVERRIDES -u MFLAGS cargo
# Staging (DESTDIR) needs no privileges; a system install does.
INSTALL = $(if $(DESTDIR),install,sudo install)
RM_ROOT = $(if $(DESTDIR),rm,sudo rm)
# Where cargo puts the binaries. A .cargo/config.toml above a worktree can
# redirect it, so a literal target/ path can be missing or stale.
TARGET_DIR = $(shell $(CARGO) metadata --no-deps --format-version 1 | grep -o '"target_directory":"[^"]*"' | cut -d'"' -f4)

build:
	$(CARGO) build --release

# The file set the AUR packages ship (PKGBUILD-git's package()).
install: build
	$(CARGO) build --release -p mbv-owner -p mbv-gui
	# A running Local Owner keeps the old build in memory, and its handshake
	# refuses a Client of another build, so stop it before the binaries move.
	# SIGTERM is the Owner's graceful shutdown: it persists its queue, announces
	# to every attached Client, and the windows close on that announcement. The
	# wait covers the wind-down, so an immediate `make run` finds a fresh Owner.
	# A staged install (DESTDIR set) stops nothing.
	@if [ -z "$(DESTDIR)" ]; then \
		pkill -TERM -x mbv-owner 2>/dev/null || true; \
		for _ in $$(seq 50); do \
			pgrep -x mbv-owner >/dev/null || break; \
			sleep 0.1; \
		done; \
	fi
	$(INSTALL) -Dm755 $(TARGET_DIR)/release/$(BINARY) $(DESTDIR)$(PREFIX)/bin/$(BINARY)
	# The GUI Client was `mbv-gui` before it became `mbv`; a stale copy would
	# start an older build that the Owner refuses.
	$(RM_ROOT) -f $(DESTDIR)$(PREFIX)/bin/mbv-gui
	$(INSTALL) -Dm755 $(TARGET_DIR)/release/mbvd $(DESTDIR)$(PREFIX)/bin/mbvd
	$(INSTALL) -Dm755 $(TARGET_DIR)/release/mbv-owner $(DESTDIR)$(PREFIX)/bin/mbv-owner
	$(INSTALL) -Dm644 contrib/mbv.desktop $(DESTDIR)$(PREFIX)/share/applications/mbv.desktop
	$(INSTALL) -Dm644 assets/icon.svg $(DESTDIR)$(PREFIX)/share/icons/hicolor/scalable/apps/mbv.svg
	$(INSTALL) -d $(DESTDIR)$(PREFIX)/share/mbv/scripts
	$(INSTALL) -m644 scripts/mbv.lua scripts/mbv_*.lua $(DESTDIR)$(PREFIX)/share/mbv/scripts/
	$(INSTALL) -Dm644 fonts/Material-Design-Iconic-Font.ttf $(DESTDIR)$(PREFIX)/share/mbv/fonts/Material-Design-Iconic-Font.ttf
	$(INSTALL) -Dm644 dist/config.toml $(DESTDIR)$(PREFIX)/share/mbv/config.toml
	$(INSTALL) -Dm644 contrib/mbvd.service $(DESTDIR)$(PREFIX)/lib/systemd/system/mbvd.service
	$(INSTALL) -Dm644 contrib/mbvd.sysusers $(DESTDIR)$(PREFIX)/lib/sysusers.d/mbvd.conf
	$(INSTALL) -Dm644 LICENSE $(DESTDIR)$(PREFIX)/share/licenses/mbv/LICENSE
	$(INSTALL) -Dm644 LICENSES/MPL-2.0.txt $(DESTDIR)$(PREFIX)/share/licenses/mbv/LICENSES/MPL-2.0.txt
	$(INSTALL) -Dm644 LICENSES/GPL-3.0.txt $(DESTDIR)$(PREFIX)/share/licenses/mbv/LICENSES/GPL-3.0.txt
	$(INSTALL) -m644 crates/mbv-gui/assets/fonts/*-OFL-1.1.txt crates/mbv-gui/assets/vendor/*.txt $(DESTDIR)$(PREFIX)/share/licenses/mbv/LICENSES/
	@if [ -f $(DESTDIR)/etc/mbv/config.toml ]; then \
		echo "Kept existing $(DESTDIR)/etc/mbv/config.toml"; \
	else \
		$(INSTALL) -Dm640 dist/mbvd.toml $(DESTDIR)/etc/mbv/config.toml; \
	fi

# Build and install mbvd onto a remote host (defaults to music.local).
# Uses an SSH control socket so password auth prompts once, and `ssh -t` so
# remote sudo can prompt on the terminal. Override with MBVD_HOST=user@host.
install-mbvd:
	$(CARGO) build --release -p mbvd
	@ctl=$$(mktemp -u /tmp/mbv-ssh-XXXXXX); \
	stage="/tmp/mbvd-install-$$$$"; \
	cleanup() { ssh -S "$$ctl" -O exit $(MBVD_HOST) >/dev/null 2>&1 || true; rm -f "$$ctl"; }; \
	trap cleanup EXIT; \
	ssh -fNM -o ControlMaster=auto -o ControlPath="$$ctl" -o ControlPersist=60 $(MBVD_HOST); \
	ssh -S "$$ctl" $(MBVD_HOST) "mkdir -p '$$stage'"; \
	scp -o ControlPath="$$ctl" \
		$(TARGET_DIR)/release/mbvd \
		contrib/mbvd.service \
		contrib/mbvd.sysusers \
		dist/mbvd.toml \
		"$(MBVD_HOST):$$stage/"; \
	ssh -t -S "$$ctl" $(MBVD_HOST) "sh -eu -c ' \
		stage=\$$1; \
		sudo systemctl stop mbvd 2>/dev/null || true; \
		sudo install -Dm755 \"\$$stage/mbvd\" $(PREFIX)/bin/mbvd; \
		sudo install -Dm644 \"\$$stage/mbvd.service\" $(PREFIX)/lib/systemd/system/mbvd.service; \
		sudo install -Dm644 \"\$$stage/mbvd.sysusers\" $(PREFIX)/lib/sysusers.d/mbvd.conf; \
		if sudo test -f /etc/mbv/config.toml; then \
			echo Kept existing /etc/mbv/config.toml; \
		else \
			sudo install -Dm640 \"\$$stage/mbvd.toml\" /etc/mbv/config.toml; \
		fi; \
		sudo systemctl daemon-reload; \
		sudo systemctl restart mbvd; \
		rm -rf \"\$$stage\"' _ '$$stage'"

uninstall:
	$(RM_ROOT) -f $(DESTDIR)$(PREFIX)/bin/$(BINARY) $(DESTDIR)$(PREFIX)/bin/mbvd $(DESTDIR)$(PREFIX)/bin/mbv-gui $(DESTDIR)$(PREFIX)/bin/mbv-owner
	$(RM_ROOT) -rf $(DESTDIR)$(PREFIX)/share/mbv $(DESTDIR)$(PREFIX)/share/licenses/mbv
	$(RM_ROOT) -f $(DESTDIR)$(PREFIX)/share/applications/mbv.desktop
	$(RM_ROOT) -f $(DESTDIR)$(PREFIX)/share/icons/hicolor/scalable/apps/mbv.svg
	$(RM_ROOT) -f $(DESTDIR)$(PREFIX)/lib/systemd/system/mbvd.service
	$(RM_ROOT) -f $(DESTDIR)$(PREFIX)/lib/sysusers.d/mbvd.conf
	@echo "Left $(DESTDIR)/etc/mbv/config.toml in place."
	# Legacy copies from the user-local installer removed in June 2026.
	rm -f $(HOME)/.local/bin/$(BINARY)
	rm -rf $(HOME)/.local/share/mbv

clean:
	cargo clean

# Only the dev profile (`target/debug`): the part of `target/` that grows with
# every dependency or flag change, because cargo never removes stale artifacts.
# It keeps the release build. Run it between large changes, not before every build:
# the next build recompiles the whole dependency graph.
clean-dev:
	cargo clean --profile dev

## Agent gates
# Agents run these make targets instead of cargo directly, so the flags live
# in one place. PKG=<package> narrows `checks` and `test` to one package; the
# default is the whole workspace (which includes mbv-gui). Where a target
# mirrors a .github/workflows/build.yml step, its comment names that step.
PKG ?=
SCOPE = $(if $(PKG),-p $(PKG),--workspace)

# Typecheck and lint in one pass: clippy compiles every target it lints.
# (CI: Lint)
checks:
	$(CARGO) clippy $(SCOPE) --all-targets -- -D warnings

format:
	$(CARGO) fmt --all

# (CI: Check formatting)
format-check:
	$(CARGO) fmt --all -- --check

# Everything rustfmt does not cover: indentation style, final newlines,
# trailing whitespace and line endings in every file type. The rules live
# in .editorconfig, the exclusions in .editorconfig-checker.json.
# (CI: EditorConfig)
editorconfig:
	editorconfig-checker

# The docs-wiki link gate: every relative link and #fragment in a wiki page
# must resolve. Offline; the mode lives in lychee.toml. Keep the input list in
# sync with the `docs-links` job's `args` in build.yml.
# (CI: Docs links)
docs-links:
	lychee --config lychee.toml AGENTS.md CONTEXT.md docs/recipes.md 'docs/adr/*.md' 'docs/invariants/*.md' 'docs/architecture/*.md' 'openspec/specs/**/*.md'

test:
	$(CARGO) nextest run --profile local $(SCOPE)

# (CI: Ast-grep tripwires)
ast:
	ast-grep test --skip-snapshot-tests
	ast-grep scan .

# (CI: Audit dependencies)
audit:
	$(CARGO) audit

# The release-profile build of every target, GUI included.
# (CI: Build release + Build GUI Client)
build-release:
	$(CARGO) build --release --all-targets
	$(CARGO) build --release -p mbv-gui

# The throttled invocation CI uses: a third of the suite stands up a real
# libmpv handle or a loopback fixture per test, and unthrottled runs fail on
# fd/thread budget. The default --workspace scope covers mbv-gui too, so one
# run is the union of CI's "Test release" and "Test mbv-gui" steps.
test-release:
	$(CARGO) nextest run --release --test-threads=4 $(SCOPE)

# The slow one: --each-feature re-checks the workspace once per feature.
# (CI: Check feature matrix)
feature-matrix:
	$(CARGO) hack check --each-feature --workspace --all-targets

## Run

# The GUI (`mbv`) starts its Owner from the sibling `mbv-owner` program, and
# the handshake refuses an Owner whose build id differs. `cargo run -p mbv-gui`
# alone leaves `mbv-owner` stale after a commit, so build both (`mbv`,
# `mbv-owner`) before the window starts.
run:
	$(CARGO) build -p mbv-owner -p mbv-gui
	$(CARGO) run -p mbv-gui

dev: run

# The same as `run`, with the release profile: an optimized build that maps
# far less code than the debug binary, for memory and speed checks.
dev-release:
	$(CARGO) build --release -p mbv-owner -p mbv-gui
	$(CARGO) run --release -p mbv-gui

# The GUI's stylesheet builds from `assets/app.css` through the Tailwind
# standalone CLI (replace-tauri-with-blitz design D11). The CLI is not in the
# repository; the developer installs the v4.3.5 release asset on PATH as
# `tailwindcss`.
gui-css:
	@command -v $(TAILWINDCSS) >/dev/null 2>&1 || { \
		echo 'tailwindcss is missing from PATH.'; \
		echo 'Install the Tailwind CSS v4.3.5 release asset:'; \
		echo '  https://github.com/tailwindlabs/tailwindcss/releases/download/v4.3.5/tailwindcss-linux-x64'; \
		echo '  SHA-256 e47695cee3f0d90623a91f3939b08bdee610eb5ad99340adff9d4145b284d6cc'; \
		echo 'and put it on PATH as tailwindcss (make TAILWINDCSS=/path names it instead).'; \
		exit 1; }; \
	$(TAILWINDCSS) -i crates/mbv-gui/assets/app.css -o crates/mbv-gui/assets/app.generated.css --minify

## Android TV app
# Cross-compiles the `mbv-android` cdylib for aarch64-linux-android and
# armv7-linux-androideabi with NDK 27.0.12077973, stages the .so files into
# android/app/src/main/jniLibs/ (gitignored), and assembles the debug APK.
# Not part of `checks`, `test`, or `release`: it needs the /opt/android-sdk
# tree. The NDK env vars are set here so the build is reproducible without
# hand-exported environment: clang (API 26, minSdk) drives both C and Rust
# linking, llvm-ar archives C static libs.
ANDROID_SDK     ?= /opt/android-sdk
ANDROID_AVD     ?= mbv-tv
ANDROID_TV_HOST ?= 192.168.0.106:5555
NDK             := $(ANDROID_SDK)/ndk/27.0.12077973
NDK_BIN         := $(NDK)/toolchains/llvm/prebuilt/linux-x86_64/bin
ADB             := $(ANDROID_SDK)/platform-tools/adb
EMULATOR        := $(ANDROID_SDK)/emulator/emulator

android-apk:
	CC_aarch64_linux_android=$(NDK_BIN)/aarch64-linux-android26-clang \
	CXX_aarch64_linux_android=$(NDK_BIN)/aarch64-linux-android26-clang++ \
	AR_aarch64_linux_android=$(NDK_BIN)/llvm-ar \
	CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$(NDK_BIN)/aarch64-linux-android26-clang \
	ANDROID_HOME=$(ANDROID_SDK) \
	$(CARGO) build -p mbv-android --target aarch64-linux-android --release
	CC_armv7_linux_androideabi=$(NDK_BIN)/armv7a-linux-androideabi26-clang \
	CXX_armv7_linux_androideabi=$(NDK_BIN)/armv7a-linux-androideabi26-clang++ \
	AR_armv7_linux_androideabi=$(NDK_BIN)/llvm-ar \
	CARGO_TARGET_ARMV7_LINUX_ANDROIDEABI_LINKER=$(NDK_BIN)/armv7a-linux-androideabi26-clang \
	ANDROID_HOME=$(ANDROID_SDK) \
	$(CARGO) build -p mbv-android --target armv7-linux-androideabi --release
	# Resolve target-dir through cargo metadata: worktree checkouts redirect it
	# (a .cargo/config.toml above the worktree shares one target dir), so a
	# literal target/ path would copy nothing.
	@target_dir=$$($(CARGO) metadata --no-deps --format-version 1 2>/dev/null \
		| grep -o '"target_directory":"[^"]*"' | head -1 | cut -d'"' -f4); \
	mkdir -p android/app/src/main/jniLibs/arm64-v8a android/app/src/main/jniLibs/armeabi-v7a; \
	cp "$$target_dir"/aarch64-linux-android/release/libmbv_android.so \
		android/app/src/main/jniLibs/arm64-v8a/libmbv_android.so; \
	cp "$$target_dir"/armv7-linux-androideabi/release/libmbv_android.so \
		android/app/src/main/jniLibs/armeabi-v7a/libmbv_android.so
	cd android && ANDROID_HOME=$(ANDROID_SDK) ./gradlew --console=plain :app:assembleDebug

# Fast local emulator build: cross-compiles `mbv-android` for x86_64 in debug
# mode (single ABI, no --release), stages libmbv_android.so into jniLibs/x86_64,
# and assembles the debug APK.
android-emu-apk:
	CC_x86_64_linux_android=$(NDK_BIN)/x86_64-linux-android26-clang \
	CXX_x86_64_linux_android=$(NDK_BIN)/x86_64-linux-android26-clang++ \
	AR_x86_64_linux_android=$(NDK_BIN)/llvm-ar \
	CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER=$(NDK_BIN)/x86_64-linux-android26-clang \
	ANDROID_HOME=$(ANDROID_SDK) \
	$(CARGO) build -p mbv-android --target x86_64-linux-android
	@target_dir=$$($(CARGO) metadata --no-deps --format-version 1 2>/dev/null \
		| grep -o '"target_directory":"[^"]*"' | head -1 | cut -d'"' -f4); \
	mkdir -p android/app/src/main/jniLibs/x86_64; \
	cp "$$target_dir"/x86_64-linux-android/debug/libmbv_android.so \
		android/app/src/main/jniLibs/x86_64/libmbv_android.so
	cd android && ANDROID_HOME=$(ANDROID_SDK) ./gradlew --console=plain :app:assembleDebug

# Builds the x86_64 debug APK and installs it onto a running emulator via ADB.
# Targets the emulator-* serial explicitly: `adb -e` matches TCP-connected
# hardware (e.g. Shield TV over Wi-Fi/LAN) as well as emulators.
android-emu-install: android-emu-apk
	@serial=$$($(ADB) devices | awk '/^emulator-[0-9]+[[:space:]]+device$$/ { print $$1; exit }'); \
	test -n "$$serial" || { echo "error: no running emulator found (start one with make android-emu-run)"; exit 1; }; \
	$(ADB) -s "$$serial" install -r android/app/build/outputs/apk/debug/app-debug.apk

# Builds the x86_64 debug APK, boots the Android TV AVD if not already running,
# installs the APK, forwards the mbvd TCP ctrl port (9876), and launches the app.
android-emu-run: android-emu-apk
	@serial=$$($(ADB) devices | awk '/^emulator-[0-9]+[[:space:]]+device$$/ { print $$1; exit }'); \
	if [ -z "$$serial" ]; then \
		if ! $(ADB) devices | grep -q '^emulator-'; then \
			echo "==> Starting Android TV emulator ($(ANDROID_AVD))..."; \
			nohup $(EMULATOR) -avd $(ANDROID_AVD) >/dev/null 2>&1 & \
		fi; \
		echo "==> Waiting for emulator to boot..."; \
		until [ -n "$$serial" ]; do \
			sleep 1; \
			serial=$$($(ADB) devices | awk '/^emulator-[0-9]+[[:space:]]+device$$/ { print $$1; exit }'); \
		done; \
	fi; \
	until [ "$$($(ADB) -s "$$serial" shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = "1" ]; do \
		sleep 1; \
	done; \
	$(ADB) -s "$$serial" install -r android/app/build/outputs/apk/debug/app-debug.apk && \
	$(ADB) -s "$$serial" forward tcp:9876 tcp:9876 && \
	$(ADB) -s "$$serial" shell am force-stop io.github.slatkin.mbv && \
	$(ADB) -s "$$serial" shell am start -n io.github.slatkin.mbv/.MainActivity

# Fast single-ABI debug deploy to a networked Android TV (default Shield TV).
# Detects the device ABI over ADB, compiles only that Rust target in debug mode,
# assembles the debug APK, installs it, and launches MainActivity.
android-tv-run:
	@$(ADB) connect $(ANDROID_TV_HOST)
	@abi=$$($(ADB) -s $(ANDROID_TV_HOST) shell getprop ro.product.cpu.abi | tr -d '\r'); \
	case "$$abi" in \
		arm64-v8a) \
			echo "==> Building debug mbv-android for arm64-v8a (aarch64-linux-android)..."; \
			CC_aarch64_linux_android=$(NDK_BIN)/aarch64-linux-android26-clang \
			CXX_aarch64_linux_android=$(NDK_BIN)/aarch64-linux-android26-clang++ \
			AR_aarch64_linux_android=$(NDK_BIN)/llvm-ar \
			CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$(NDK_BIN)/aarch64-linux-android26-clang \
			ANDROID_HOME=$(ANDROID_SDK) \
			$(CARGO) build -p mbv-android --target aarch64-linux-android || exit 1; \
			rust_target=aarch64-linux-android ;; \
		armeabi-v7a) \
			echo "==> Building debug mbv-android for armeabi-v7a (armv7-linux-androideabi)..."; \
			CC_armv7_linux_androideabi=$(NDK_BIN)/armv7a-linux-androideabi26-clang \
			CXX_armv7_linux_androideabi=$(NDK_BIN)/armv7a-linux-androideabi26-clang++ \
			AR_armv7_linux_androideabi=$(NDK_BIN)/llvm-ar \
			CARGO_TARGET_ARMV7_LINUX_ANDROIDEABI_LINKER=$(NDK_BIN)/armv7a-linux-androideabi26-clang \
			ANDROID_HOME=$(ANDROID_SDK) \
			$(CARGO) build -p mbv-android --target armv7-linux-androideabi || exit 1; \
			rust_target=armv7-linux-androideabi ;; \
		*) \
			echo "error: unsupported device ABI '$$abi' on $(ANDROID_TV_HOST)"; \
			exit 1 ;; \
	esac; \
	target_dir=$$($(CARGO) metadata --no-deps --format-version 1 2>/dev/null \
		| grep -o '"target_directory":"[^"]*"' | head -1 | cut -d'"' -f4); \
	mkdir -p "android/app/src/main/jniLibs/$$abi"; \
	cp "$$target_dir/$$rust_target/debug/libmbv_android.so" \
		"android/app/src/main/jniLibs/$$abi/libmbv_android.so"
	cd android && ANDROID_HOME=$(ANDROID_SDK) ./gradlew --console=plain :app:assembleDebug
	$(ADB) -s $(ANDROID_TV_HOST) install -r android/app/build/outputs/apk/debug/app-debug.apk
	$(ADB) -s $(ANDROID_TV_HOST) shell am force-stop io.github.slatkin.mbv
	$(ADB) -s $(ANDROID_TV_HOST) shell am start -n io.github.slatkin.mbv/.MainActivity

check-code-file-lines:
	./scripts/check-code-file-lines.sh

test-check-code-file-lines:
	./scripts/check-code-file-lines-test.sh

## Release
# `make release VERSION=0.8.9 SUMMARY="short summary"` runs the CI gate set
# (the make targets above, each leaning on the others rather than open-coded
# cargo commands), bumps Cargo.toml + PKGBUILD, updates Cargo.lock, commits,
# and pushes. On main it also tags and pushes the tag; the tag push triggers
# the PKGBUILD publish run (tarball, debs, GitHub release, AUR hand-off). On
# a feature branch it only commits the version bump: merge, then
# `make release-tag VERSION=...`. PKGBUILD sha256sums becomes 'SKIP' here;
# build.yml fills in the real hash after building the release tarball.
#
# The gates are prerequisites of `release` and run in the order listed, the
# same order as the CI steps. Never run with -j: their order is the point.
# A gate failure means the tag push would fail CI the same way — fix the
# cause, never bypass the gate.
VERSION ?=
SUMMARY ?=
# Cargo.toml carries the bare version; the tag and the commit message carry
# the v prefix.
RELVERSION := $(patsubst v%,%,$(VERSION))
TAG := v$(RELVERSION)

release-preflight:
	@test -n "$(VERSION)" || { echo 'usage: make release VERSION=0.8.9 SUMMARY="short summary"'; exit 1; }
	@test -n "$(SUMMARY)" || { echo 'error: SUMMARY is empty (make release VERSION=0.8.9 SUMMARY="short summary")'; exit 1; }
	@test -z "$$(git status --porcelain --untracked-files=no)" || { echo 'error: uncommitted changes to tracked files'; echo 'commit them before running a release (untracked *.md files are fine)'; exit 1; }
	@untracked="$$(git ls-files --others --exclude-standard | grep -vE '\.md$$' || true)"; \
	test -z "$$untracked" || { echo 'error: untracked non-markdown files would be left out of the release'; echo "$$untracked"; echo 'commit or remove them before running a release (untracked *.md files are fine)'; exit 1; }
	@test -n "$$(git branch --show-current)" || { echo 'error: detached HEAD is not supported for release prep'; exit 1; }
	@! git rev-parse -q --verify "refs/tags/$(TAG)" >/dev/null 2>&1 || { echo 'error: tag $(TAG) already exists locally'; exit 1; }
	@git fetch origin --quiet
	@! git ls-remote --exit-code --tags origin "refs/tags/$(TAG)" >/dev/null 2>&1 || { echo 'error: tag $(TAG) already exists on origin'; exit 1; }
	@echo "==> Releasing $(TAG): $(SUMMARY)"

release: release-preflight format-check editorconfig docs-links checks ast audit build-release test-release feature-matrix
	@echo "==> Bumping Cargo.toml to $(RELVERSION)..."
	sed -i 's/^version = ".*"/version = "$(RELVERSION)"/' Cargo.toml
	@echo "==> Bumping PKGBUILD to $(RELVERSION)..."
	sed -i 's/^pkgver=.*/pkgver=$(RELVERSION)/' PKGBUILD
	sed -i "s/^sha256sums=.*/sha256sums=('SKIP')/" PKGBUILD
	@echo "==> cargo build (updates Cargo.lock)..."
	$(CARGO) build
	@echo "==> Committing..."
	git add Cargo.toml Cargo.lock PKGBUILD
	git commit --no-verify --allow-empty -m "Release $(TAG): $(SUMMARY)"
	@if [ "$$(git branch --show-current)" = "main" ]; then \
		echo "==> git push origin main..."; \
		git push origin main; \
		echo "==> git tag $(TAG)..."; \
		git tag "$(TAG)"; \
		echo "==> git push origin $(TAG)..."; \
		git push origin "$(TAG)"; \
	else \
		echo "==> Release committed on $$(git branch --show-current) (not main)."; \
		echo "    PR-merge into main, then tag with: make release-tag VERSION=$(RELVERSION)"; \
	fi

# For a release committed on a feature branch, once that branch has merged:
# fetches origin/main, tags it, pushes the tag. On main `make release`
# already tagged; never run this there.
release-tag:
	@test -n "$(VERSION)" || { echo 'usage: make release-tag VERSION=0.8.9'; exit 1; }
	@! git rev-parse -q --verify "refs/tags/$(TAG)" >/dev/null 2>&1 || { echo 'error: tag $(TAG) already exists locally'; exit 1; }
	@git fetch origin --quiet
	@! git ls-remote --exit-code --tags origin "refs/tags/$(TAG)" >/dev/null 2>&1 || { echo 'error: tag $(TAG) already exists on origin'; exit 1; }
	@echo "==> Tagging origin/main as $(TAG)..."
	git tag "$(TAG)" "$$(git rev-parse origin/main)"
	@echo "==> git push origin $(TAG)..."
	git push origin "$(TAG)"
	@echo "==> Pushed $(TAG). The publish run: https://github.com/slatkin/mbv/actions"
