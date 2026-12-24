// swift-tools-version:5.7
import Foundation
import PackageDescription

let package = Package(
    name: "NightglassPlayer",
    platforms: [.iOS(.v15)],
    products: [.library(name: "NightglassPlayer", type: .static, targets: ["NightglassPlayer"])],
    dependencies: [.package(name: "Tauri", path: ProcessInfo.processInfo.environment["DEP_TAURI_IOS_LIBRARY_PATH"]!)],
    targets: [.target(name: "NightglassPlayer", dependencies: ["Tauri"], path: "Sources")]
)
