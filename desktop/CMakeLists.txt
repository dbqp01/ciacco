cmake_minimum_required(VERSION 3.21)
project(CiaccoDesktop VERSION 5.0.1 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

# Large generated QML units exceed the standard PE/COFF section count in GNU Debug builds.
if(MINGW AND CMAKE_CXX_COMPILER_ID STREQUAL "GNU")
    add_compile_options("$<$<COMPILE_LANGUAGE:CXX>:-Wa,-mbig-obj>")
endif()

find_package(Qt6 6.12 REQUIRED COMPONENTS
    Quick
    QuickControls2
    QuickEffects
    ShaderTools
    Widgets
    Network
    Svg
)

qt_standard_project_setup(REQUIRES 6.12)

set(CIACCO_CORE_SOURCES
    src/startup_problem.h
    src/startup_problem.cpp
    src/core_bridge.h
    src/core_bridge.cpp
    src/album_listing_model.cpp
    src/album_listing_model.h
    src/artist_listing_model.cpp
    src/artist_listing_model.h
    src/track_catalog.cpp
    src/track_catalog.h
    src/profile_network.h
    src/profile_network.cpp
    src/shell_controller.h
    src/shell_controller.cpp
    src/synesthesia_pass.h
    src/synesthesia_pass.cpp
)

qt_add_executable(ciacco_desktop src/main.cpp ${CIACCO_CORE_SOURCES})

# Embed the actual Ciacco mark as a Windows PE icon for Explorer and taskbar.
if(WIN32)
    enable_language(RC)
    configure_file(assets/ciacco.rc.in ciacco.rc @ONLY)
    target_sources(ciacco_desktop PRIVATE "${CMAKE_CURRENT_BINARY_DIR}/ciacco.rc")
    set_source_files_properties("${CMAKE_CURRENT_BINARY_DIR}/ciacco.rc" PROPERTIES
        OBJECT_DEPENDS "${CMAKE_CURRENT_SOURCE_DIR}/assets/ciacco.ico")
endif()

set_source_files_properties(qml/Theme.qml PROPERTIES QT_QML_SINGLETON_TYPE TRUE)

set(CIACCO_QML_FILES
        qml/Main.qml
        qml/Theme.qml
        qml/Store.qml
        qml/Sidebar.qml
        qml/PlaybackBar.qml
        qml/QueuePanel.qml
        qml/components/AppIcon.qml
        qml/components/GlyphScore.js
        qml/components/CiaccoGlyphs.js
        qml/components/ButtonGesture.qml
        qml/components/GestureButton.qml
        qml/components/GestureMenuItem.qml
        qml/components/StageMotion.qml
        qml/components/BrandMark.qml
        qml/components/PlayGlyph.qml
        qml/components/IconButton.qml
        qml/components/NavItem.qml
        qml/components/SeekBar.qml
        qml/components/SyncedLyrics.qml
        qml/components/LyricsAssistant.qml
        qml/components/PluginAccountCollection.qml
        qml/components/JamHostLab.qml
        qml/components/AlbumCard.qml
        qml/components/HomeShelves.qml
        qml/components/HomeContext.qml
        qml/components/PluginHomeFeed.qml
        qml/components/PluginBrowser.qml
        qml/components/PluginEntry.qml
        qml/components/PlaylistSaveControl.qml
        qml/components/PluginTrackReactionControl.qml
        qml/components/ArtistTrackPages.qml
        qml/components/PluginAccountPanel.qml
        qml/components/UnifiedLibraryShowcase.qml
        qml/components/TrackRow.qml
        qml/components/ToggleSwitch.qml
        qml/components/SettingsColors.qml
        qml/components/SettingRow.qml
        qml/components/SectionLabel.qml
        qml/components/EmptyState.qml
        qml/components/CollectionDiscoveryButton.qml
        qml/components/Toast.qml
        qml/components/CoverArt.qml
        qml/components/CroppedCoverTexture.qml
        qml/components/ArtistPortrait.qml
        qml/components/WheelFlow.qml
        qml/components/GlassSurface.qml
        qml/components/SoftShadow.qml
        qml/components/RadialWash.qml
        qml/components/LyricsSyncPreview.qml
        qml/components/EqPreview.qml
        qml/components/ActionButton.qml
        qml/components/EqBandSlider.qml
        qml/components/ValueSlider.qml
        qml/components/JobProgress.qml
        qml/effects/EffectCanvas.qml
        qml/effects/SynesthesiaField.qml
        qml/effects/Synesthesia.js
        qml/views/HomeView.qml
        qml/views/HighlightsView.qml
        qml/views/LibraryView.qml
        qml/views/TracksView.qml
        qml/views/AlbumsView.qml
        qml/views/ArtistsView.qml
        qml/views/ArtistIndex.qml
        qml/views/ArtistShelf.qml
        qml/views/ArtistProfile.qml
        qml/views/GenresView.qml
        qml/views/FoldersView.qml
        qml/views/PlaylistsView.qml
        qml/views/LyricsAiView.qml
        qml/views/SourcesView.qml
        qml/views/SettingsView.qml
        qml/views/SearchView.qml
        qml/views/NowPlayingView.qml
        qml/views/EqualizerView.qml
        qml/views/LyricsStudio.qml
        qml/views/LyricsCompare.qml
        qml/views/OnboardingView.qml
        qml/views/OnboardingJourney.qml
        qml/views/OnboardingScene.qml
        qml/views/OnboardingWorkshop.qml
        qml/views/OnboardingWorkshopButton.qml
        qml/views/OnboardingWorkshopLinks.qml
        qml/views/OnboardingDemoArt.qml
        qml/views/OnboardingWorkshopWords.qml
        qml/views/OnboardingWorkshopCollection.qml
        qml/views/OnboardingWorkshopSound.qml
        qml/views/OnboardingWorkshopLooks.qml
        qml/views/OnboardingDemoField.qml
        qml/views/OnboardingMap.qml
        qml/views/OnboardingThread.qml
        qml/views/OnboardingPlan.js
        qml/windows/FloatingPlayer.qml
)

# Local Ciacco artwork for known plugins. Embedded for product and QuickTest.
set(CIACCO_PLUGIN_MARKS
    qml/marks/internet-radio.svg
    qml/marks/community-bridge.svg
)

# Iteration only: embed the same sources but skip compiling each QML/JS file
# into its own C++ translation unit. Never use this for Release or benchmarks.
option(CIACCO_DEV_QML "Skip ahead-of-time QML compilation in single-config Debug builds" OFF)
set(_ciacco_app_qml_options)
if(CIACCO_DEV_QML)
    if(CMAKE_CONFIGURATION_TYPES OR NOT CMAKE_BUILD_TYPE STREQUAL "Debug")
        message(FATAL_ERROR "CIACCO_DEV_QML requires a single-config Debug build")
    endif()
    list(APPEND _ciacco_app_qml_options NO_CACHEGEN)
endif()

qt_add_qml_module(ciacco_desktop
    URI Ciacco.Desktop
    VERSION 5.0
    ${_ciacco_app_qml_options}
    QML_FILES ${CIACCO_QML_FILES}
    RESOURCES ${CIACCO_PLUGIN_MARKS}
)

qt_add_resources(ciacco_desktop "app_assets"
    PREFIX "/"
    FILES
        assets/ciacco-mark.png
)

set(CIACCO_SYN_SHADERS
    qml/effects/shaders/syn_orbs.vert
    qml/effects/shaders/syn_orbs.frag
    qml/effects/shaders/syn_blur.frag
    qml/effects/shaders/syn_comp.frag
    qml/effects/shaders/syn_ink.frag
)

qt6_add_shaders(ciacco_desktop "synesthesia_shaders"
      BATCHABLE
    PREFIX "/qt/qml/Ciacco/Desktop"
    FILES ${CIACCO_SYN_SHADERS}
)

# Match the C++ profile; a Release shell linked against the debug core is slow.
if(CMAKE_BUILD_TYPE STREQUAL "Debug")
    set(_ciacco_default_rust_profile debug)
else()
    set(_ciacco_default_rust_profile release)
endif()
set(CIACCO_RUST_PROFILE "${_ciacco_default_rust_profile}" CACHE STRING "Rust target profile directory (debug or release)")
set(CIACCO_RUST_TARGET_DIR "${CMAKE_CURRENT_SOURCE_DIR}/../target/${CIACCO_RUST_PROFILE}")
set(CIACCO_DESKTOP_BRIDGE_INCLUDE "${CIACCO_RUST_TARGET_DIR}/ciacco-ffi/include")
if(DEFINED ENV{CIACCO_DESKTOP_BRIDGE_INCLUDE} AND NOT "$ENV{CIACCO_DESKTOP_BRIDGE_INCLUDE}" STREQUAL "")
    set(CIACCO_DESKTOP_BRIDGE_INCLUDE "$ENV{CIACCO_DESKTOP_BRIDGE_INCLUDE}")
endif()

if(MSVC)
    set(CIACCO_DESKTOP_FFI_LIB "${CIACCO_RUST_TARGET_DIR}/ciacco_desktop_ffi.lib")
else()
    set(CIACCO_DESKTOP_FFI_LIB "${CIACCO_RUST_TARGET_DIR}/libciacco_desktop_ffi.a")
endif()

function(ciacco_link_native target)
    target_include_directories(${target} PRIVATE
        "${CIACCO_DESKTOP_BRIDGE_INCLUDE}"
    )

    target_link_libraries(${target} PRIVATE
        Qt6::Quick
        Qt6::QuickControls2
        Qt6::QuickEffects
        Qt6::Widgets
        Qt6::Network
        Qt6::Svg
        "${CIACCO_DESKTOP_FFI_LIB}"
    )

    if(WIN32)
        target_link_libraries(${target} PRIVATE
            ws2_32 advapi32 userenv bcrypt ntdll crypt32 secur32 iphlpapi
            ole32 oleaut32 shell32 gdi32 comdlg32 propsys dwmapi
        )
    endif()
endfunction()
ciacco_link_native(ciacco_desktop)

set_target_properties(ciacco_desktop PROPERTIES
    WIN32_EXECUTABLE TRUE
)

# Strip MinGW COFF/DWARF symbol tables (~100 MB from Rust + C++ static archives)
# on Release/MinSizeRel builds while keeping Debug/RelWithDebInfo symbols intact.
if(MINGW AND CMAKE_CXX_COMPILER_ID STREQUAL "GNU")
    target_link_options(ciacco_desktop PRIVATE "$<$<CONFIG:Release,MinSizeRel>:-s>")
endif()

include(CTest)
if(BUILD_TESTING)
    configure_file("tests/fixtures/offscreen-screen.json" "ciacco-test-screen.json" COPYONLY)
    set(CIACCO_TEST_ENV "QT_QUICK_BACKEND=software;QT_QPA_PLATFORM=offscreen:configfile=ciacco-test-screen.json")
    # Qt's Windows offscreen adapter does not reliably find Segoe UI itself.
    # Measure the real system fonts instead of a one-em fallback glyph.
    if(WIN32 AND IS_DIRECTORY "$ENV{WINDIR}/Fonts")
        list(APPEND CIACCO_TEST_ENV "QT_QPA_FONTDIR=$ENV{WINDIR}/Fonts")
    endif()
    option(CIACCO_UI_TESTS "Build the isolated Qt Quick UI integration tests" OFF)
    if(CIACCO_UI_TESTS)
        find_package(Qt6 6.12 REQUIRED COMPONENTS QuickTest Test)
        find_package(Python3 3.11 REQUIRED COMPONENTS Interpreter)
        qt_add_executable(ciacco_startup_tests tests/startup.cpp src/startup_problem.cpp)
        target_include_directories(ciacco_startup_tests PRIVATE src)
        target_link_libraries(ciacco_startup_tests PRIVATE Qt6::Test Qt6::Widgets Qt6::Network)
        target_compile_definitions(ciacco_startup_tests PRIVATE
            CIACCO_EXECUTABLE="$<TARGET_FILE:ciacco_desktop>")
        add_dependencies(ciacco_startup_tests ciacco_desktop)
        add_test(NAME desktop_startup COMMAND ciacco_startup_tests
            -o "${CMAKE_CURRENT_BINARY_DIR}/desktop-startup-results.txt,txt")
        set_tests_properties(desktop_startup PROPERTIES
            ENVIRONMENT "${CIACCO_TEST_ENV}"
            TIMEOUT 180)

        qt_add_executable(ciacco_ui_tests tests/quick_main.cpp ${CIACCO_CORE_SOURCES})
        qt_add_qml_module(ciacco_ui_tests
            URI Ciacco.Desktop VERSION 5.0
            OUTPUT_DIRECTORY "${CMAKE_CURRENT_BINARY_DIR}/tests/Ciacco/Desktop"
            NO_CACHEGEN NO_LINT NO_GENERATE_QMLTYPES
            QML_FILES ${CIACCO_QML_FILES}
            RESOURCES ${CIACCO_PLUGIN_MARKS}
        )
        qt6_add_shaders(ciacco_ui_tests "synesthesia_shaders_tests"
              BATCHABLE
            PREFIX "/qt/qml/Ciacco/Desktop"
            FILES ${CIACCO_SYN_SHADERS}
        )
        ciacco_link_native(ciacco_ui_tests)
        target_include_directories(ciacco_ui_tests PRIVATE src)
        target_link_libraries(ciacco_ui_tests PRIVATE Qt6::QuickTest)
        target_compile_definitions(ciacco_ui_tests PRIVATE
            QUICK_TEST_SOURCE_DIR="${CMAKE_CURRENT_SOURCE_DIR}/tests/quick")
        add_test(NAME desktop_ui
            COMMAND "${Python3_EXECUTABLE}" -I
                "${CMAKE_CURRENT_SOURCE_DIR}/tests/fixtures/run_native_ui.py"
                "$<TARGET_FILE:ciacco_ui_tests>"
                -o "${CMAKE_CURRENT_BINARY_DIR}/desktop-ui-results.txt,txt"
                -o -,txt)
        # Allow the full suite on loaded CI hosts without changing per-case deadlines.
        set_tests_properties(desktop_ui PROPERTIES
            ENVIRONMENT "${CIACCO_TEST_ENV}"
            TIMEOUT 520)
    endif()

    set(smoke_profile "${CMAKE_CURRENT_BINARY_DIR}/smoke-profile")
    foreach(asset IN ITEMS manifest.json index.js)
        configure_file("../plugins/internet-radio/${asset}"
                       "${smoke_profile}/plugins/internet-radio/${asset}" COPYONLY)
    endforeach()
    add_test(NAME desktop_smoke
        COMMAND ciacco_desktop --smoke --smoke-radio --no-audio --no-agent-api --no-sync
                --app-data "${smoke_profile}" --playlists "${smoke_profile}/Playlists"
    )
    set_tests_properties(desktop_smoke PROPERTIES
        ENVIRONMENT "${CIACCO_TEST_ENV}"
        TIMEOUT 180
    )
endif()

# Keep the cover sampler available in the app and its isolated QuickTest renderer.
foreach(_target IN ITEMS ciacco_desktop ciacco_ui_tests)
    if(TARGET ${_target})
        qt6_add_shaders(${_target} "${_target}_cover_shader"
            PREFIX "/qt/qml/Ciacco/Desktop"
            FILES qml/components/cropped_cover.frag)
    endif()
endforeach()

install(TARGETS ciacco_desktop
    BUNDLE DESTINATION .
    RUNTIME DESTINATION .
)
qt_generate_deploy_qml_app_script(
    TARGET ciacco_desktop
    OUTPUT_SCRIPT deploy_script
    NO_UNSUPPORTED_PLATFORM_ERROR
)
install(SCRIPT ${deploy_script})
