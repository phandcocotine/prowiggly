#import <AVFoundation/AVFoundation.h>

@interface Movie : NSObject
@property (strong) AVAssetWriter *writer;
@property (strong) AVAssetWriterInput *input;
@property (strong) AVAssetWriterInputPixelBufferAdaptor *adapter;
@property unsigned w,h,rate;
@end
@implementation Movie
@end

// Called only on the media worker. The Rust caller owns one retained Movie
// and supplies a complete RGBA image for the duration of each call.
void *pw_movie(const char *path,unsigned w,unsigned h,unsigned fps,uint8_t quality) {
    @autoreleasepool {
        Movie *m=[Movie new];
        m.w=w;m.h=h;m.rate=fps;
        NSURL *file=[NSURL fileURLWithPath:[NSString stringWithUTF8String:path]];
        // Rust reserved this staging path with create_new. AVAssetWriter needs a fresh path.
        if(![[NSFileManager defaultManager] removeItemAtURL:file error:nil])return NULL;
        m.writer=[[AVAssetWriter alloc] initWithURL:file fileType:AVFileTypeMPEG4 error:nil];
        int rate=MIN(60000000,MAX(400000,w*(double)h*fps*(0.045+0.003*quality)));
        NSDictionary *settings=@{AVVideoCodecKey:AVVideoCodecTypeH264,AVVideoWidthKey:@(w),
            AVVideoHeightKey:@(h),AVVideoCompressionPropertiesKey:@{AVVideoAverageBitRateKey:@(rate)}};
        m.input=[AVAssetWriterInput assetWriterInputWithMediaType:AVMediaTypeVideo outputSettings:settings];
        m.adapter=[AVAssetWriterInputPixelBufferAdaptor assetWriterInputPixelBufferAdaptorWithAssetWriterInput:m.input sourcePixelBufferAttributes:
            @{(id)kCVPixelBufferPixelFormatTypeKey:@(kCVPixelFormatType_32BGRA),
              (id)kCVPixelBufferWidthKey:@(w),(id)kCVPixelBufferHeightKey:@(h)}];
        if(![m.writer canAddInput:m.input])return NULL;
        [m.writer addInput:m.input];
        if(![m.writer startWriting])return NULL;
        [m.writer startSessionAtSourceTime:kCMTimeZero];
        return (__bridge_retained void *)m;
    }
}
bool pw_append(void *handle,unsigned index,const uint8_t *rgba) {
    @autoreleasepool {
        Movie *m=(__bridge Movie *)handle;
        for(int n=0;!m.input.readyForMoreMediaData;n++){
            if(n>3000||m.writer.status!=AVAssetWriterStatusWriting)return false;
            [NSThread sleepForTimeInterval:0.005];
        }
        CVPixelBufferRef b=NULL;
        if(!m.adapter.pixelBufferPool || CVPixelBufferPoolCreatePixelBuffer(NULL,m.adapter.pixelBufferPool,&b)!=kCVReturnSuccess)return false;
        if(CVPixelBufferLockBaseAddress(b,0)!=kCVReturnSuccess){CVPixelBufferRelease(b);return false;}
        for(unsigned y=0;y<m.h;y++){
            uint8_t *dst=(uint8_t *)CVPixelBufferGetBaseAddress(b)+y*CVPixelBufferGetBytesPerRow(b);
            for(unsigned x=0;x<m.w;x++,rgba+=4,dst+=4){
                dst[0]=rgba[2];dst[1]=rgba[1];dst[2]=rgba[0];dst[3]=255;
            }
        }
        CVPixelBufferUnlockBaseAddress(b,0);
        BOOL ok=[m.adapter appendPixelBuffer:b withPresentationTime:CMTimeMake(index,m.rate)];
        CVPixelBufferRelease(b);
        return ok;
    }
}
bool pw_finish(void *handle,bool cancel) {
    @autoreleasepool {
        Movie *m=(__bridge_transfer Movie *)handle;
        if(cancel){[m.writer cancelWriting];return false;}
        [m.input markAsFinished];
        dispatch_semaphore_t done=dispatch_semaphore_create(0);
        [m.writer finishWritingWithCompletionHandler:^{dispatch_semaphore_signal(done);}];
        if(dispatch_semaphore_wait(done,dispatch_time(DISPATCH_TIME_NOW,30*NSEC_PER_SEC))){[m.writer cancelWriting];return false;}
        return m.writer.status==AVAssetWriterStatusCompleted;
    }
}
