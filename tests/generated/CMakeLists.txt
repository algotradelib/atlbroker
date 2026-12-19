# Generated headers compiled and run, from ATLBROKER_OUT, where the `generated_headers` test in tests/cpp.rs writes
# them: each header compiled alone with its client instantiated, and the sample's rules in test-sample.cpp.
cmake_minimum_required(VERSION 3.20)
project(atlbroker_generated LANGUAGES CXX)

include(${CMAKE_CURRENT_SOURCE_DIR}/../support/atlbroker-test.cmake)
find_package(Catch2 3 CONFIG REQUIRED)
set(ATLBROKER_OUT "" CACHE PATH "The generated headers")
if(NOT ATLBROKER_OUT)
  message(FATAL_ERROR "set ATLBROKER_OUT to the directory atlbroker wrote the headers into")
endif()

enable_testing()

file(GLOB headers "${ATLBROKER_OUT}/*.hpp")
foreach(header IN LISTS headers)
  get_filename_component(name "${header}" NAME_WE)
  set(source "#include <${name}.hpp>\n\ntemplate class algotradelib::adapter::BasicBroker<${name}::Operations>;\n")
  if(name MATCHES "cmdatl")
    string(APPEND source "\nint main() {\n  auto* connect = &cmdatl_adapter::connect;\n  (void)connect;\n  return 0;\n}\n")
  else()
    string(APPEND source "\nint main() {\n  return 0;\n}\n")
  endif()
  file(WRITE "${CMAKE_CURRENT_BINARY_DIR}/compile-${name}.cpp" "${source}")
  add_executable(compile-${name} "${CMAKE_CURRENT_BINARY_DIR}/compile-${name}.cpp")
  target_include_directories(compile-${name} PRIVATE ${ATLBROKER_OUT})
  atlbroker_test_target(compile-${name})
endforeach()

add_executable(test-sample test-sample.cpp)
target_include_directories(test-sample PRIVATE ${ATLBROKER_OUT})
# The library first: a Catch2 from a shared prefix (Homebrew) would put that prefix's algotradelib ahead of it.
atlbroker_test_target(test-sample)
target_link_libraries(test-sample PRIVATE Catch2::Catch2WithMain)
add_test(NAME test-sample COMMAND test-sample)
