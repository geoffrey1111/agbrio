#ifndef AGBRIO_SCALAR_H
#define AGBRIO_SCALAR_H
#include <stdbool.h>
#include <math.h>

// Portable projection used by UIKit after checking the JSON object's type.
// Unknown, null and non-finite values must not become a fabricated reading.
typedef struct { bool known; double value; } AGScalar;
static inline AGScalar AGFiniteScalar(bool numeric, double value) {
  AGScalar result = {numeric && isfinite(value), 0};
  if (result.known) result.value = value;
  return result;
}
static inline AGScalar AGPercentFraction(AGScalar percent) {
  if (!percent.known) return percent;
  percent.value = fmax(0, fmin(1, percent.value / 100));
  return percent;
}
#endif
