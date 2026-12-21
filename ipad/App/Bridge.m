#import <UIKit/UIKit.h>
#import <UIKit/UIGestureRecognizerSubclass.h>
#import <UniformTypeIdentifiers/UniformTypeIdentifiers.h>
#import <AVFoundation/AVFoundation.h>
#import <QuartzCore/QuartzCore.h>

extern void pw_start(void);
extern void pw_selected(const char *, bool, bool);
static bool interrupted;
static __weak UIWindow *editor;

@interface PencilObserver : UIGestureRecognizer
@end
// Record only scalar values. UITouch objects are owned by UIKit and may have
// expired by the time winit flushes an event batch into the Rust UI.
typedef struct { uint64_t identifier; float p, x, y; } Sample;
static Sample recent[128];
static unsigned nextSample;
@implementation PencilObserver
- (BOOL)canPreventGestureRecognizer:(UIGestureRecognizer *)other { return NO; }
- (BOOL)canBePreventedByGestureRecognizer:(UIGestureRecognizer *)other { return NO; }
- (void)observe:(NSSet<UITouch *> *)touches {
    for (UITouch *t in touches) {
        uint64_t uid=(uintptr_t)(__bridge void *)t;
        Sample a={.identifier=uid,.p=-1};
        if (t.type==UITouchTypePencil) {
            CGFloat tilt=(M_PI_2-t.altitudeAngle)*180/M_PI;
            CGFloat direction=[t azimuthAngleInView:self.view];
            a.p=t.maximumPossibleForce>0 ? MIN(1,MAX(0.01,t.force/t.maximumPossibleForce)):1;
            a.x=tilt*cos(direction);
            a.y=tilt*sin(direction);
        }
        recent[nextSample++%128]=a;
    }
}
- (void)touchesBegan:(NSSet *)set withEvent:(UIEvent *)event { [self observe:set]; }
- (void)touchesMoved:(NSSet *)set withEvent:(UIEvent *)event { [self observe:set]; }
- (void)touchesEnded:(NSSet *)set withEvent:(UIEvent *)event { self.state=UIGestureRecognizerStateFailed; }
- (void)touchesCancelled:(NSSet *)set withEvent:(UIEvent *)event { self.state=UIGestureRecognizerStateFailed; }
@end
bool pw_sample(uint64_t uid,float *out) {
    for(unsigned i=0;i<128;i++){
        Sample a=recent[(nextSample-1-i)%128];
        if(a.identifier==uid){out[0]=a.p;out[1]=a.x;out[2]=a.y;return a.p>=0;}
    }
    return false;
}
bool pw_phone(void) {
    return UIDevice.currentDevice.userInterfaceIdiom==UIUserInterfaceIdiomPhone;
}
void pw_safe_area(float *pair) {
    UIEdgeInsets safe = editor.safeAreaInsets;
    pair[0] = safe.top;
    pair[1] = safe.bottom;
    pair[2] = safe.left;
    pair[3] = safe.right;
}
// wgpu sizes its drawable to winit's inner size, but the parent UIView spans
// the whole screen. Keep the Metal layer at native aspect ratio after rotation.
bool pw_layout_metal(void) {
    UIView *host=editor.rootViewController.view;
    for (CALayer *layer in host.layer.sublayers) {
        if (![layer isKindOfClass:CAMetalLayer.class]) continue;
        CGRect target=UIEdgeInsetsInsetRect(host.bounds,editor.safeAreaInsets);
        if (!CGRectEqualToRect(layer.frame,target)) {
            [CATransaction begin];
            [CATransaction setDisableActions:YES];
            layer.frame=target;
            [CATransaction commit];
        }
        return true;
    }
    return false;
}
bool pw_suspended(void){bool b=interrupted;interrupted=false;return b;}

@interface Files : NSObject <UIDocumentPickerDelegate>
@end
@implementation Files
- (void)documentPickerWasCancelled:(UIDocumentPickerViewController *)picker { pw_selected(NULL,false,true); }
- (void)documentPicker:(UIDocumentPickerViewController *)picker didPickDocumentsAtURLs:(NSArray<NSURL *> *)urls {
    if(!urls.count) {pw_selected(NULL,false,true);return;}
    for(NSInteger i=0;i<urls.count;i++){
        NSURL *url=urls[i];
        pw_selected(url.path.UTF8String,false,i+1==urls.count);
    }
}
@end
static Files *files;
static UIViewController *presenter(void) {
    if(!editor) {
        for(UIScene *scene in UIApplication.sharedApplication.connectedScenes) {
            if([scene isKindOfClass:UIWindowScene.class]){
                for(UIWindow *w in ((UIWindowScene *)scene).windows) if(w.isKeyWindow && w.rootViewController)editor=w;
            }
        }
    }
    UIViewController *vc=editor.rootViewController;
    while(vc.presentedViewController) vc=vc.presentedViewController;
    return vc;
}
#import <Photos/Photos.h>

// Called only by a background encoder. Keep the temporary file until Photos
// confirms the transaction, even if the artist closes the export sheet.
int pw_add_to_photos(const char *path) {
    @autoreleasepool {
        if ([NSThread isMainThread]) return 2;
        NSURL *url = [NSURL fileURLWithPath:[NSString stringWithUTF8String:path]];
        dispatch_semaphore_t finished = dispatch_semaphore_create(0);
        __block PHAuthorizationStatus access = PHAuthorizationStatusNotDetermined;
        [PHPhotoLibrary requestAuthorizationForAccessLevel:PHAccessLevelAddOnly
            handler:^(PHAuthorizationStatus status) {
                access = status;
                dispatch_semaphore_signal(finished);
            }];
        dispatch_semaphore_wait(finished, DISPATCH_TIME_FOREVER);
        if (access != PHAuthorizationStatusAuthorized && access != PHAuthorizationStatusLimited) return 1;
        PHAssetResourceType type = [url.pathExtension isEqualToString:@"mp4"]
            ? PHAssetResourceTypeVideo : PHAssetResourceTypePhoto;
        NSError *error = nil;
        BOOL ok = [[PHPhotoLibrary sharedPhotoLibrary] performChangesAndWait:^{
            PHAssetCreationRequest *request = [PHAssetCreationRequest creationRequestForAsset];
            [request addResourceWithType:type fileURL:url options:nil];
        } error:&error];
        if (!ok) NSLog(@"ProWiggly Photos export: %@",error);
        return ok ? 0 : 2;
    }
}

void pw_pick(bool multiple){
    UIViewController *vc=presenter();
    if(!vc){pw_selected("Files is unavailable",true,true);return;}
    UIDocumentPickerViewController *picker=[[UIDocumentPickerViewController alloc] initForOpeningContentTypes:@[UTTypeData] asCopy:YES];
    picker.allowsMultipleSelection=multiple;
    picker.delegate=files;
    [vc presentViewController:picker animated:YES completion:nil];
}
void pw_name(const char *title){
    UIViewController *vc=presenter();
    if(!vc){pw_selected("Cannot present save dialog",true,true);return;}
    UIAlertController *a=[UIAlertController alertControllerWithTitle:@"Save artwork" message:(pw_phone()?@"Files  ›  On My iPhone  ›  ProWiggly":@"Files  ›  On My iPad  ›  ProWiggly") preferredStyle:UIAlertControllerStyleAlert];
    [a addTextFieldWithConfigurationHandler:^(UITextField *field){ field.text=[NSString stringWithUTF8String:title];field.clearButtonMode=UITextFieldViewModeWhileEditing;}];
    __weak UIAlertController *weak=a;
    [a addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:^(UIAlertAction *action){pw_selected(NULL,false,true);}]];
    [a addAction:[UIAlertAction actionWithTitle:@"Save" style:UIAlertActionStyleDefault handler:^(UIAlertAction *action){
        NSString *name=[weak.textFields.firstObject.text stringByTrimmingCharactersInSet:NSCharacterSet.whitespaceAndNewlineCharacterSet];
        if(!name.length || [name containsString:@"/"]){pw_selected("Enter a valid artwork name",true,true);return;}
        pw_selected(name.UTF8String,false,true);
    }]];
    [vc presentViewController:a animated:YES completion:nil];
}

const char *pw_fonts(void) {
    static NSString *list;
    static dispatch_once_t once;
    dispatch_once(&once,^{list=[[UIFont.familyNames sortedArrayUsingSelector:@selector(localizedCaseInsensitiveCompare:)] componentsJoinedByString:@"\n"];});
    return list.UTF8String;
}
void pw_text(const char *family,const char *body,float size,uint32_t flags,float angle,float x,float y,uint32_t w,uint32_t h,uint8_t *alpha,float *extent,float tracking,float leading,uint32_t align) {
    @autoreleasepool {
        NSString *name=[NSString stringWithUTF8String:family];
        NSString *text=[NSString stringWithUTF8String:body];
        UIFont *font=[UIFont fontWithName:name size:size] ?: [UIFont fontWithName:[UIFont fontNamesForFamilyName:name].firstObject ?: @"Helvetica" size:size] ?: [UIFont systemFontOfSize:size];
        UIFontDescriptorSymbolicTraits traits=((flags&1)?UIFontDescriptorTraitBold:0)|((flags&2)?UIFontDescriptorTraitItalic:0);
        UIFontDescriptor *descriptor=[font.fontDescriptor fontDescriptorWithSymbolicTraits:traits];
        if(descriptor)font=[UIFont fontWithDescriptor:descriptor size:size];
        NSDictionary *attrs=@{NSFontAttributeName:font,NSForegroundColorAttributeName:UIColor.whiteColor,NSKernAttributeName:@(tracking)};
        NSArray<NSString *> *lines=[text componentsSeparatedByString:@"\n"];
        CGFloat width=0;
        for(NSString *line in lines)width=MAX(width,[line sizeWithAttributes:attrs].width);
        extent[0]=ceil(width);extent[1]=ceil(font.lineHeight+(lines.count-1)*size*leading);
        if(!alpha)return;
        CGColorSpaceRef space=CGColorSpaceCreateDeviceGray();
        CGContextRef c=CGBitmapContextCreate(alpha,w,h,8,w,space,kCGImageAlphaNone);
        CGColorSpaceRelease(space);
        if(!c)return;
        CGContextTranslateCTM(c,0,h);CGContextScaleCTM(c,1,-1);
        CGContextTranslateCTM(c,x,y);CGContextRotateCTM(c,angle);
        UIGraphicsPushContext(c);
        CGFloat top=0;
        for(NSString *line in lines){
            [line drawAtPoint:CGPointMake((width-[line sizeWithAttributes:attrs].width)*align/2,top) withAttributes:attrs];
            top+=size*leading;
        }
        UIGraphicsPopContext();CGContextRelease(c);
    }
}

int main(int argc,char **argv) {
    @autoreleasepool {
        files=[Files new];
        NSNotificationCenter *center=NSNotificationCenter.defaultCenter;
        [center addObserverForName:UIWindowDidBecomeKeyNotification object:nil queue:nil usingBlock:^(NSNotification *n){
            UIWindow *window=n.object;
            if(editor || !window.rootViewController || window.windowLevel!=UIWindowLevelNormal)return;
            editor=window;
            PencilObserver *p=[PencilObserver new];
            p.cancelsTouchesInView=NO;p.delaysTouchesEnded=NO;p.delaysTouchesBegan=NO;
            [window addGestureRecognizer:p];
        }];
        [center addObserverForName:UIApplicationWillResignActiveNotification object:nil queue:nil usingBlock:^(NSNotification *note){interrupted=true;}];
        pw_start();
    }
    return 0;
}

#import <Metal/Metal.h>
#import <QuartzCore/QuartzCore.h>
bool pw_has_metal(void) {
    return MTLCreateSystemDefaultDevice()!=nil;
}
// Virtualized Macs can have no Metal adapter. Present the same workspace
// through a non-interactive Core Animation layer on those simulators.
void pw_present(void *view,const uint8_t *bytes,uint32_t w,uint32_t h) {
    @autoreleasepool {
        UIView *host=(__bridge UIView *)view;
        static CALayer *layer;
        [CATransaction begin];
        [CATransaction setDisableActions:YES];
        if (!layer)layer=[CALayer layer];
        if(layer.superlayer!=host.layer)[host.layer addSublayer:layer];
        layer.frame=host.bounds;
        CFDataRef pixels=CFDataCreate(NULL,bytes,(CFIndex)w*h*4);
        CGDataProviderRef data=CGDataProviderCreateWithCFData(pixels);
        CGColorSpaceRef space=CGColorSpaceCreateDeviceRGB();
        CGImageRef image=CGImageCreate(w,h,8,32,4*w,space,kCGImageAlphaPremultipliedLast|kCGBitmapByteOrder32Big,data,NULL,false,kCGRenderingIntentDefault);
        layer.contents=(__bridge id)image;
        CGImageRelease(image);
        CGColorSpaceRelease(space);
        CGDataProviderRelease(data);
        CFRelease(pixels);
        [CATransaction commit];
    }
}
