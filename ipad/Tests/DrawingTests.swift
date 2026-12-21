import XCTest
final class DrawingTests: XCTestCase {
    func testPainting() throws {
        let app = XCUIApplication()
        continueAfterFailure = false
        app.launchEnvironment["PROWIGGLY_METAL"]="1"
        app.launch()
        XCTAssertTrue(app.wait(for: .runningForeground, timeout: 45))
        XCUIDevice.shared.orientation = .landscapeLeft
        sleep(3)
        func point(_ x: CGFloat,_ y: CGFloat) -> XCUICoordinate {
            app.coordinate(withNormalizedOffset: CGVector(dx:x,dy:y))
        }
        func shot(_ name: String) {
            let image = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
            image.name = name
            image.lifetime = .keepAlways
            add(image)
        }
        shot("Workspace")
        point(0.38,0.43).press(forDuration:0.08,thenDragTo:point(0.50,0.59))
        point(0.50,0.59).press(forDuration:0.08,thenDragTo:point(0.62,0.39))
        sleep(2)
        shot("Paint")
        let w=app.frame.width, h=app.frame.height
        XCTAssertGreaterThan(w,h)
        let x=(w-968)/2+74
        point(x/w,55/h).tap()
        sleep(1)
        shot("File")
        point(x/w,220/h).tap()
        let alert = app.alerts["Save artwork"]
        XCTAssertTrue(alert.waitForExistence(timeout:8))
        alert.buttons["Save"].tap()
        sleep(3)
        XCTAssertEqual(app.state,.runningForeground)
        XCUIDevice.shared.orientation = .portrait
        sleep(2)
        shot("Portrait")
        XCTAssertGreaterThan(app.frame.height,app.frame.width)
        app.terminate()
        app.launch()
        sleep(2)
        XCUIDevice.shared.orientation = .landscapeLeft
        sleep(2)
        point(x/w,55/h).tap()
        sleep(1)
        point(x/w,159/h).tap()
        sleep(2)
        shot("Gallery")
        point(0.5-245/w,0.5-140/h).tap()
        sleep(2)
        shot("Reopened")
        XCTAssertEqual(app.state,.runningForeground)
    }
}
