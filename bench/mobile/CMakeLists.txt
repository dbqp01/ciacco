cmake_minimum_required(VERSION 3.21)

project(CiaccoMobileMock VERSION 0.1 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

find_package(Qt6 6.9 REQUIRED COMPONENTS Quick)

qt_standard_project_setup()

qt_add_executable(ciacco_mobile
    main.cpp
)

qt_add_resources(ciacco_mobile "qml"
    PREFIX "/qml"
    BASE "qml"
    FILES
        qml/Mobile.qml
        qml/MobileHome.qml
        qml/MobileAlbums.qml
        qml/MobileNowPlaying.qml
        qml/MobileAlbumTile.qml
        qml/MobileIconButton.qml
        qml/TransportIcon.qml
        qml/NavButton.qml
        qml/Store.qml
        qml/Theme.qml
        qml/Data.qml
)

qt_add_resources(ciacco_mobile "assets"
    PREFIX "/assets"
    BASE "assets"
    FILES
        assets/la-casa-verde.png
        assets/cover-01.webp
        assets/cover-02.webp
        assets/cover-03.webp
        assets/cover-04.webp
        assets/cover-05.webp
        assets/cover-06.webp
        assets/cover-07.webp
        assets/cover-08.webp
        assets/cover-09.webp
        assets/cover-10.webp
        assets/cover-11.webp
        assets/cover-12.webp
        assets/cover-damelov.webp
        assets/ciacco-mark.png
)

target_link_libraries(ciacco_mobile PRIVATE Qt6::Quick)

set_target_properties(ciacco_mobile PROPERTIES
    QT_ANDROID_PACKAGE_NAME "io.ciacco.mobilemock"
    QT_ANDROID_APP_NAME "Ciacco"
    QT_ANDROID_MIN_SDK_VERSION 28
    QT_ANDROID_TARGET_SDK_VERSION 35
    QT_ANDROID_COMPILE_SDK_VERSION "android-36"
)
