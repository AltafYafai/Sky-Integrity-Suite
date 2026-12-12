// SPDX-License-Identifier: GPL-3.0-only
#include "runtime.hpp"
#include "pthread_keys.hpp"
#include <fcntl.h>
#include <unistd.h>

extern "C" void sky_pif_module_entry(sky::Table *, JNIEnv *);
extern "C" void sky_pif_companion(int);
#ifdef SKY_HAS_LANGUAGE_SPOOF
extern "C" void sky_language_module_entry(sky::Table *, JNIEnv *);
extern "C" void sky_language_companion(int);
#endif
#ifdef SKY_HAS_DEVICE_FAKER
extern "C" void sky_faker_module_entry(sky::Table *, JNIEnv *);
// The Rust companion owns a duplicate; this entry owns and closes the incoming fd.
extern "C" void sky_faker_companion(int);
#endif

namespace {
class Runtime : public zygisk::ModuleBase {
public:
    sky::Table *host = nullptr;
    sky::Engine integrity, faker, language;
    void initialize(sky::Table *platform, JNIEnv *env) {
        host = platform;
        integrity.initialize(platform, env, sky_pif_module_entry, 0);
#ifdef SKY_HAS_LANGUAGE_SPOOF
        language.initialize(platform, env, sky_language_module_entry, 2);
#endif
#ifdef SKY_HAS_DEVICE_FAKER
        faker.initialize(platform, env, sky_faker_module_entry, 1);
#endif
    }
    void preAppSpecialize(zygisk::AppSpecializeArgs *args) override {
        // PIF claims its process only when its own config/gates keep its hooks resident.
        integrity.pre(args);
        if (integrity.unload) faker.pre(args);
        language.pre(args);
    }
    void postAppSpecialize(const zygisk::AppSpecializeArgs *args) override {
        integrity.post(args);
        faker.post(args);
        language.post(args);
        release();
    }
    void preServerSpecialize(zygisk::ServerSpecializeArgs *args) override {
        for (auto *engine : {&integrity, &faker, &language}) {
            if (engine->abi) engine->abi->preServerSpecialize(engine->abi->impl, args);
        }
    }
    void postServerSpecialize(const zygisk::ServerSpecializeArgs *args) override {
        for (auto *engine : {&integrity, &faker, &language}) {
            if (engine->abi) engine->abi->postServerSpecialize(engine->abi->impl, args);
        }
        release();
    }
private:
    void release() {
        // A child can never unload code while the other child still needs it.
        if (integrity.unload && faker.unload && language.unload && host->setOption
            && sky::pthread_keys_allow_unload())
            host->setOption(host->impl, zygisk::DLCLOSE_MODULE_LIBRARY);
    }
};
}
extern "C" [[gnu::visibility("default")]]
void zygisk_module_entry(sky::Table *table, JNIEnv *env) {
    if (!table || !table->registerModule) return;
    static Runtime runtime;
    static sky::Abi abi(&runtime);
    if (!table->registerModule(table, &abi)) return;
    runtime.initialize(table, env);
}
extern "C" [[gnu::visibility("default")]]
void zygisk_companion_entry(int fd) {
    struct Close { int fd; ~Close() { close(fd); } } owned_client{fd};
    unsigned char identity = 255;
    if (!sky::channel(fd, identity, false)) return;
    sky::keep_pthread_keys();
    if (identity == 0) sky_pif_companion(fd);
#ifdef SKY_HAS_LANGUAGE_SPOOF
    else if (identity == 2) sky_language_companion(fd);
#endif
#ifdef SKY_HAS_DEVICE_FAKER
    else if (identity == 1) {
        int owned = fcntl(fd, F_DUPFD_CLOEXEC, 0);
        if (owned >= 0) sky_faker_companion(owned);
    }
#endif
}
