#import <CoreML/CoreML.h>
#import <CoreImage/CoreImage.h>
#import <ImageIO/ImageIO.h>
#import <UniformTypeIdentifiers/UniformTypeIdentifiers.h>

static void report_error(char *buffer, size_t capacity, NSString *message) {
    if (capacity > 0) snprintf(buffer, capacity, "%s", message.UTF8String ?: "");
}

static double linear(double x) {
    return x <= 0.04045 ? x / 12.92 : pow((x + 0.055) / 1.055, 2.4);
}
static double srgb(double x) {
    return x <= 0.0031308 ? 12.92 * x : 1.055 * pow(x, 1.0 / 2.4) - 0.055;
}
static double lab_f(double x) {
    return x > 216.0/24389.0 ? cbrt(x) : (24389.0/27.0 * x + 16) / 116;
}
static double lab_inv(double x) {
    return x > 6.0/29.0 ? x*x*x : (116*x - 16) / (24389.0/27.0);
}
static uint8_t rgb_byte(double x) {
    return isfinite(x) ? (uint8_t)round(fmax(0., fmin(1., srgb(x))) * 255) : 0;
}

static NSMutableData *source_rgba(CGImageRef image, size_t width, size_t height) {
    NSMutableData *buffer = [NSMutableData dataWithLength:width * height * 4];
    CGColorSpaceRef color = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGContextRef context = CGBitmapContextCreate(buffer.mutableBytes, width, height, 8, width * 4, color,
        kCGImageAlphaPremultipliedLast | kCGBitmapByteOrder32Big);
    CGColorSpaceRelease(color);
    if (!context) return nil;
    CGContextSetInterpolationQuality(context, kCGInterpolationHigh);
    CGContextDrawImage(context, CGRectMake(0, 0, width, height), image);
    CGContextRelease(context);
    return buffer;
}

static MLFeatureValue *dd_input(CGImageRef source, NSError **error) {
    size_t width = 512, height = 512, plane = width * height;
    NSMutableData *pixels = source_rgba(source, width, height);
    if (!pixels) return nil;
    MLMultiArray *tensor = [[MLMultiArray alloc] initWithShape:@[@1,@3,@512,@512]
        dataType:MLMultiArrayDataTypeFloat32 error:error];
    if (!tensor) return nil;
    float *output = tensor.dataPointer;
    const uint8_t *input = pixels.bytes;
    for (size_t i = 0; i < plane; i++) {
        const uint8_t *pixel = input + 4*i;
        double luma = 0.2126*linear(pixel[0]/255.) + 0.7152*linear(pixel[1]/255.) + 0.0722*linear(pixel[2]/255.);
        float gray = (float)srgb(luma);
        output[i] = output[i + plane] = output[i + 2*plane] = gray;
    }
    return [MLFeatureValue featureValueWithMultiArray:tensor];
}

static float sample_ab(const float *plane, double x, double y) {
    x = fmax(0., fmin(511., x));
    y = fmax(0., fmin(511., y));
    size_t x0 = (size_t)x, y0 = (size_t)y;
    size_t x1 = MIN(x0 + 1, 511), y1 = MIN(y0 + 1, 511);
    double dx = x - x0, dy = y - y0;
    return (float)((1-dy)*((1-dx)*plane[y0*512+x0]+dx*plane[y0*512+x1])
                 + dy*((1-dx)*plane[y1*512+x0]+dx*plane[y1*512+x1]));
}

static CGImageRef dd_output(CGImageRef source, MLMultiArray *ab) {
    if (![ab.shape isEqualToArray:@[@1,@2,@512,@512]]) return NULL;
    if (ab.dataType != MLMultiArrayDataTypeFloat32 && ab.dataType != MLMultiArrayDataTypeFloat16) return NULL;
    NSInteger channels = ab.strides[1].integerValue;
    NSInteger rows = ab.strides[2].integerValue;
    NSInteger columns = ab.strides[3].integerValue;
    NSMutableData *planes = [NSMutableData dataWithLength:2 * 512 * 512 * sizeof(float)];
    float *chroma = planes.mutableBytes;
    for (size_t band = 0; band < 2; band++) {
        for (size_t y = 0; y < 512; y++) {
            for (size_t x = 0; x < 512; x++) {
                size_t index = band*channels + y*rows + x*columns;
                chroma[(band*512 + y)*512 + x] = ab.dataType == MLMultiArrayDataTypeFloat32
                    ? ((const float *)ab.dataPointer)[index] : ((const _Float16 *)ab.dataPointer)[index];
            }
        }
    }
    size_t width = CGImageGetWidth(source), height = CGImageGetHeight(source);
    if (!width || !height || width > 12000 || height > 12000) return NULL;
    NSMutableData *buffer = source_rgba(source, width, height);
    if (!buffer) return NULL;
    uint8_t *pixels = buffer.mutableBytes;
    for (size_t y = 0; y < height; y++) {
        for (size_t x = 0; x < width; x++) {
            uint8_t *rgba = pixels + (y*width+x)*4;
            double alpha = rgba[3] / 255.;
            if (alpha <= 0) continue;
            double yy = 0.2126*linear(rgba[0]/(255.*alpha))
                      + 0.7152*linear(rgba[1]/(255.*alpha))
                      + 0.0722*linear(rgba[2]/(255.*alpha));
            double f = lab_f(yy);
            double u = (x + .5)*512./width - .5, v = (y + .5)*512./height - .5;
            double X = .95047 * lab_inv(f + sample_ab(chroma,u,v)/500.);
            double Z = 1.08883 * lab_inv(f - sample_ab(chroma + 512*512,u,v)/200.);
            rgba[0] = (uint8_t)round(alpha * rgb_byte(3.2404542*X - 1.5371385*yy - .4985314*Z));
            rgba[1] = (uint8_t)round(alpha * rgb_byte(-.9692660*X + 1.8760108*yy + .0415560*Z));
            rgba[2] = (uint8_t)round(alpha * rgb_byte(.0556434*X - .2040259*yy + 1.0572252*Z));
        }
    }
    CGColorSpaceRef color = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGDataProviderRef data = CGDataProviderCreateWithCFData((__bridge CFDataRef)buffer);
    CGImageRef result = CGImageCreate(width, height, 8, 32, width*4, color,
        kCGImageAlphaPremultipliedLast | kCGBitmapByteOrder32Big, data, NULL, true, kCGRenderingIntentDefault);
    CGColorSpaceRelease(color);
    CGDataProviderRelease(data);
    return result;
}

bool adelasia_apply_image_model(const char *modelPath, const char *inputPath, const char *outputPath,
                                char *message, size_t capacity) {
    @autoreleasepool {
        NSURL *modelURL = [NSURL fileURLWithPath:[NSString stringWithUTF8String:modelPath]];
        NSURL *input = [NSURL fileURLWithPath:[NSString stringWithUTF8String:inputPath]];
        NSURL *output = [NSURL fileURLWithPath:[NSString stringWithUTF8String:outputPath]];
        BOOL compile = ![modelURL.pathExtension.lowercaseString isEqualToString:@"mlmodelc"];
        NSError *error = nil;
        NSURL *compiled = compile ? [MLModel compileModelAtURL:modelURL error:&error] : modelURL;
        if (!compiled) {
            report_error(message, capacity, error.localizedDescription);
            return false;
        }
        BOOL succeeded = NO;
        @try {
            MLModel *model = [MLModel modelWithContentsOfURL:compiled configuration:[MLModelConfiguration new]
                error:&error];
            if (!model) return false;
            NSDictionary<NSString *, MLFeatureDescription *> *inputDescriptions = model.modelDescription.inputDescriptionsByName;
            NSString *key = inputDescriptions.allKeys.firstObject;
            MLFeatureDescription *feature = key ? inputDescriptions[key] : nil;
            BOOL ddcolor = feature.type == MLFeatureTypeMultiArray && [key isEqualToString:@"image"]
                && [feature.multiArrayConstraint.shape isEqualToArray:@[@1,@3,@512,@512]]
                && model.modelDescription.outputDescriptionsByName[@"ab_channels"] != nil;
            if (inputDescriptions.count != 1 || (feature.type != MLFeatureTypeImage && !ddcolor)) {
                report_error(message, capacity, @"Usa DDColor Tiny oppure un modello Core ML con ingresso e uscita di tipo immagine.");
                return false;
            }
            CIImage *inputImage = [CIImage imageWithContentsOfURL:input];
            CIContext *context = [CIContext context];
            CGImageRef original = inputImage ? [context createCGImage:inputImage fromRect:inputImage.extent] : NULL;
            if (!original) return false;
            CGImageRef result = NULL;
            @try {
                MLFeatureValue *value = ddcolor ? dd_input(original, &error)
                    : [MLFeatureValue featureValueWithCGImage:original constraint:feature.imageConstraint options:nil error:&error];
                if (!value) return false;
                MLDictionaryFeatureProvider *features = [[MLDictionaryFeatureProvider alloc] initWithDictionary:@{key:value} error:&error];
                id<MLFeatureProvider> prediction = features ? [model predictionFromFeatures:features error:&error] : nil;
                if (!prediction) return false;
                if (ddcolor) {
                    result = dd_output(original, [prediction featureValueForName:@"ab_channels"].multiArrayValue);
                } else {
                    for (NSString *name in prediction.featureNames) {
                        CVPixelBufferRef buffer = [prediction featureValueForName:name].imageBufferValue;
                        if (!buffer) continue;
                        CIImage *image = [CIImage imageWithCVPixelBuffer:buffer];
                        result = [context createCGImage:image fromRect:image.extent];
                        break;
                    }
                }
                if (!result) {
                    report_error(message, capacity, @"Il modello non ha prodotto un’immagine compatibile.");
                    return false;
                }
                CGImageDestinationRef destination = CGImageDestinationCreateWithURL((__bridge CFURLRef)output, CFSTR("public.png"), 1, NULL);
                if (destination) {
                    CGImageDestinationAddImage(destination, result, NULL);
                    succeeded = CGImageDestinationFinalize(destination);
                    CFRelease(destination);
                }
            } @finally {
                CGImageRelease(original);
                if (result) CGImageRelease(result);
            }
        } @catch (NSException *exception) {
            report_error(message, capacity, exception.reason);
        } @finally {
            if (compile) [NSFileManager.defaultManager removeItemAtURL:compiled error:NULL];
            if (!succeeded && error) report_error(message, capacity, error.localizedDescription);
        }
        return succeeded;
    }
}
