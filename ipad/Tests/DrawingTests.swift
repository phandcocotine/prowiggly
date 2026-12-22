import XCTest
final class DrawingTests: XCTestCase {
    func testPainting() throws {
        let app = XCUIApplication()
        continueAfterFailure = false
        app.launchEnvironment["PROWIGGLY_METAL"]="1"
        app.launch()
        XCTAssertTrue(app.wait(for: .runningForeground, timeout: 45))
        if UIDevice.current.userInterfaceIdiom == .phone {
            try phonePainting(app)
            return
        }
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

extension DrawingTests {
    private func phonePainting(_ app:XCUIApplication) throws {
        XCUIDevice.shared.orientation = .portrait
        sleep(3)
        let w=app.frame.width, h=app.frame.height
        XCTAssertLessThan(w,h)
        func point(_ x: CGFloat,_ y: CGFloat) -> XCUICoordinate {
            app.coordinate(withNormalizedOffset: CGVector(dx:x,dy:y))
        }
        func shot(_ name:String) {
            let item=XCTAttachment(screenshot:XCUIScreen.main.screenshot())
            item.name=name
            item.lifetime = .keepAlways
            add(item)
        }
        let top:CGFloat=95/h
        let bottom:CGFloat=1-77/h
        shot("Workspace")
        point(0.18,0.44).press(forDuration:0.09,thenDragTo:point(0.47,0.55))
        sleep(1)
        point(0.64,bottom).tap()
        sleep(1)
        point(0.47,0.55).press(forDuration:0.09,thenDragTo:point(0.80,0.41))
        sleep(2)
        shot("Paint")
        point(0.50,top).tap()
        let alert=app.alerts["Save artwork"]
        XCTAssertTrue(alert.waitForExistence(timeout:8))
        alert.buttons["Save"].tap()
        sleep(3)
        point(0.10,bottom).tap()
        sleep(1)
        shot("BrushLibrary")
        point(0.10,bottom).tap()
        sleep(1)
        XCUIDevice.shared.orientation = .landscapeLeft
        sleep(2)
        XCTAssertGreaterThan(app.frame.width,app.frame.height)
        shot("Landscape")
        // Reopen the saved revision without creating a recovery copy.
        XCUIDevice.shared.orientation = .portrait
        sleep(1)
        app.terminate()
        XCUIDevice.shared.orientation = .portrait
        app.launch()
        sleep(3)
        point(0.10,top).tap()
        sleep(1)
        shot("File")
        point(0.25,197/h).tap()
        sleep(2)
        shot("Gallery")
        point(0.20,0.5-94/h).tap()
        sleep(2)
        shot("Reopened")
        point(0.10,top).tap()
        sleep(1)
        point(0.25,336/h).tap()
        sleep(1)
        shot("Paper")
        point(0.45,0.50+78/h).tap()
        sleep(2)
        shot("Textured")
        point(0.10,top).tap()
        sleep(1)
        point(0.25,310/h).tap()
        let system = XCUIApplication(bundleIdentifier:"com.apple.springboard")
        let allow = system.alerts.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Allow'")).firstMatch
        if allow.waitForExistence(timeout:15) { allow.tap() }
        // First use can start the Photos daemon after consent. Leave the
        // app running until PhotoKit has time to commit on a cold simulator.
        sleep(18)
        shot("PhotoExport")
        XCTAssertEqual(app.state,.runningForeground)
    }
}
