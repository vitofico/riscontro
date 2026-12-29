# WorkManager persists these names across upgrades and constructs workers by reflection.
-keep class io.theficos.riscontro.** extends androidx.work.ListenableWorker {
    public <init>(android.content.Context, androidx.work.WorkerParameters);
}
# Keep the frame in the failure log readable. See Throwable.diagnostic.
-keepnames class io.theficos.riscontro.Reader, io.theficos.riscontro.Api
