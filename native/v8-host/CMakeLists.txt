add_library(frockzee_v8_host STATIC src/v8_host.cpp)

target_include_directories(frockzee_v8_host
    PUBLIC ${CMAKE_CURRENT_SOURCE_DIR}/include
)

target_compile_features(frockzee_v8_host PUBLIC cxx_std_20)
