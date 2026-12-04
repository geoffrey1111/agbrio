#include "../native/AGScalar.h"
#include <assert.h>
#include <stdio.h>

int main(void) {
  // Missing/null/non-numeric JSON objects take the numeric=false branch in
  // AGScalarValue before any Objective-C numeric selector can be invoked.
  AGScalar absent = AGFiniteScalar(false, 75);
  assert(!absent.known && absent.value == 0);
  AGScalar meter = AGPercentFraction(absent);
  assert(!meter.known && meter.value == 0);
  assert(!AGFiniteScalar(true, NAN).known);
  assert(!AGFiniteScalar(true, INFINITY).known);
  assert(!AGFiniteScalar(true, -INFINITY).known);
  assert(AGFiniteScalar(true, 0).known);
  assert(AGPercentFraction(AGFiniteScalar(true, 75)).value == .75);
  assert(AGPercentFraction(AGFiniteScalar(true, -1)).value == 0);
  assert(AGPercentFraction(AGFiniteScalar(true, 101)).value == 1);
  puts("PASS: production scalar projections (not a UIKit runtime test)");
  return 0;
}
