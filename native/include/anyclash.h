/* libanyclash 的 C ABI。跨边界数据一律是 UTF-8 JSON，详见 docs/architecture.md。 */
#ifndef ANYCLASH_H
#define ANYCLASH_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

enum ac_kernel { AC_KERNEL_MIHOMO = 0, AC_KERNEL_SING_BOX = 1, AC_KERNEL_XRAY = 2 };

/* 库版本，静态字符串，不要释放。 */
const char *ac_version(void);

/* 统一模型 JSON → 指定内核的原生配置。返回 JSON 信封，用 ac_free 释放：
 *   {"ok":true,"format":"yaml"|"json","config":"...","warnings":["..."]}
 *   {"ok":false,"error":"..."} */
char *ac_compile(const char *profile_json, size_t len, uint8_t kernel);

/* 释放本库返回的字符串；NULL 无操作。 */
void ac_free(char *s);

#ifdef __cplusplus
}
#endif

#endif
