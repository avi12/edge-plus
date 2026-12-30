// Unit tests for organization_id.h.
#include <cstdio>
#include <string_view>
#include "edge/api/network/organization_id.h"

namespace edgeplus::edge {

static_assert(IsOrganizationId("0a1b2c3d-4e5f-6071-8293-a4b5c6d7e8f9"),
              "a uuid is an id");
static_assert(IsOrganizationId("0A1B2C3D-4E5F-6071-8293-A4B5C6D7E8F9"),
              "so is one in capitals");
static_assert(!IsOrganizationId(""), "nothing is none");
static_assert(!IsOrganizationId("0a1b2c3d-4e5f"), "a part of one is none");
static_assert(!IsOrganizationId("0a1b2c3d-4e5f-6071-8293-a4b5c6d7e8f90"),
              "one with more after it is none");
static_assert(!IsOrganizationId("\"a1b2c3d-4e5f-6071-8293-a4b5c6d7e8f\""),
              "a quoted text is none");
static_assert(!IsOrganizationId("0a1b2c3d-4e5f-6071-8293/a4b5c6d7e8f9"),
              "a dash can't be another character");
static_assert(!IsOrganizationId("0a1b2c3d4-e5f-6071-8293-a4b5c6d7e8f9"),
              "nor stand elsewhere");
static_assert(!IsOrganizationId("------------------------------------"),
              "dashes alone are none");
static_assert(!IsOrganizationId("0a1b2c3g-4e5f-6071-8293-a4b5c6d7e8f9"),
              "every other character is a hexadecimal digit");

}  // namespace edgeplus::edge

int main() {
  std::printf("OK: 10 checks passed\n");
  return 0;
}
