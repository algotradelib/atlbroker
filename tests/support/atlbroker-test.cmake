# What every C++ test target shares: C++17, the installed algotradelib, warnings (errors but on MSVC), and
# AddressSanitizer with UndefinedBehaviorSanitizer when ATLBROKER_SANITIZE is on.

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
if(NOT CMAKE_BUILD_TYPE AND NOT CMAKE_CONFIGURATION_TYPES)
  set(CMAKE_BUILD_TYPE Release)
endif()

option(ATLBROKER_SANITIZE "Build with AddressSanitizer and UndefinedBehaviorSanitizer" OFF)

find_package(algotradelib CONFIG REQUIRED)

# Adds the flags above to `target`.
function(atlbroker_test_target target)
  target_link_libraries(${target} PRIVATE algotradelib::algotradelib)
  target_compile_options(${target} PRIVATE
    $<$<CXX_COMPILER_ID:MSVC>:/W4 /bigobj>
    $<$<NOT:$<CXX_COMPILER_ID:MSVC>>:-Wall -Wextra -Wpedantic -Werror>)
  if(ATLBROKER_SANITIZE)
    if(MSVC)
      message(FATAL_ERROR "ATLBROKER_SANITIZE: AddressSanitizer with UndefinedBehaviorSanitizer needs Clang or GCC")
    endif()
    target_compile_options(${target} PRIVATE -fsanitize=address,undefined -fno-sanitize-recover=all -fno-omit-frame-pointer)
    target_link_options(${target} PRIVATE -fsanitize=address,undefined)
  endif()
endfunction()
