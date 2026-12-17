#[cfg(target_os = "android")]
mod android_impl {
    use anyhow::anyhow;
    use jni::errors::LogErrorAndDefault;
    use jni::objects::{Global, JByteArray, JClass, JFloatArray, JObject, JString, JValue};
    use jni::sys::{jboolean, jfloat, jint, jlong};
    use jni::{EnvUnowned, JavaVM, jni_sig, jni_str};
    use parking_lot::Mutex;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, OnceLock};
    use ytm_app::bridge::{EdgeInsets, LoginKind, MediaAction, MediaMetadataSnapshot, PlatformBridge, SoftInputEvent};

    struct SharedQueues {
        login_cookie: Mutex<Option<(LoginKind, String)>>,
        media_actions: Mutex<Vec<MediaAction>>,
        insets: Mutex<EdgeInsets>,
        back_pressed: AtomicBool,
        rec_pcm: Mutex<Vec<f32>>,
        soft_input: Mutex<Option<SoftInputEvent>>,
    }

    impl Default for SharedQueues {
        fn default() -> Self {
            Self {
                login_cookie: Mutex::new(None),
                media_actions: Mutex::new(Vec::new()),
                insets: Mutex::new(EdgeInsets::default()),
                back_pressed: AtomicBool::new(false),
                rec_pcm: Mutex::new(Vec::new()),
                soft_input: Mutex::new(None),
            }
        }
    }

    static QUEUES: OnceLock<SharedQueues> = OnceLock::new();

    fn queues() -> &'static SharedQueues {
        QUEUES.get_or_init(SharedQueues::default)
    }

    struct AndroidBridgeImpl {
        app: android_activity::AndroidApp,
        jvm: Arc<JavaVM>,
        bridge_cls: Global<JClass<'static>>,
        data_dir: PathBuf,
        cache_dir: PathBuf,
        download_dir: PathBuf,
        last_sent_art_vid: Mutex<String>,
    }

    impl AndroidBridgeImpl {
        fn call_string_getter(&self, method: &jni::strings::JNIStr) -> Option<String> {
            self.jvm
                .attach_current_thread(|env| -> jni::errors::Result<Option<String>> {
                    let val = env.call_static_method(
                        &self.bridge_cls,
                        method,
                        jni_sig!("()Ljava/lang/String;"),
                        &[],
                    )?;
                    let obj = val.l()?;
                    if obj.is_null() {
                        return Ok(None);
                    }
                    let jstr = unsafe { JString::from_raw(env, obj.into_raw()) };
                    let s = jstr.try_to_string(env)?;
                    Ok(Some(s))
                })
                .ok()
                .flatten()
        }
    }

    impl PlatformBridge for AndroidBridgeImpl {
        fn is_android(&self) -> bool {
            true
        }

        fn data_dir(&self) -> PathBuf {
            self.data_dir.clone()
        }

        fn cache_dir(&self) -> PathBuf {
            self.cache_dir.clone()
        }

        fn download_dir(&self) -> PathBuf {
            self.download_dir.clone()
        }

        fn read_secret(&self, key: &str) -> Option<String> {
            let key_owned = key.to_string();
            let res = self
                .jvm
                .attach_current_thread(|env| -> jni::errors::Result<Option<String>> {
                    let jk = env.new_string(&key_owned)?;
                    let val = env.call_static_method(
                        &self.bridge_cls,
                        jni_str!("getSecret"),
                        jni_sig!("(Ljava/lang/String;)Ljava/lang/String;"),
                        &[JValue::Object(&jk)],
                    )?;
                    let obj = val.l()?;
                    if obj.is_null() {
                        return Ok(None);
                    }
                    let jstr = unsafe { JString::from_raw(env, obj.into_raw()) };
                    Ok(Some(jstr.try_to_string(env)?))
                })
                .ok()
                .flatten();
            if res.is_some() {
                return res;
            }
            use ytm_core::vault::CredentialVault;
            ytm_core::vault::FileVault::new(self.data_dir.join("vault_fallback.bin"))
                .get_secret(key)
                .ok()
                .flatten()
        }

        fn write_secret(&self, key: &str, value: &str) -> anyhow::Result<()> {
            let k = key.to_string();
            let v = value.to_string();
            let res = self.jvm.attach_current_thread(|env| -> jni::errors::Result<()> {
                let jk = env.new_string(&k)?;
                let jv = env.new_string(&v)?;
                env.call_static_method(
                    &self.bridge_cls,
                    jni_str!("setSecret"),
                    jni_sig!("(Ljava/lang/String;Ljava/lang/String;)V"),
                    &[JValue::Object(&jk), JValue::Object(&jv)],
                )?;
                Ok(())
            });
            if let Err(e) = res {
                use ytm_core::vault::CredentialVault;
                ytm_core::vault::FileVault::new(self.data_dir.join("vault_fallback.bin"))
                    .set_secret(key, value)
                    .map_err(|_| anyhow!("JNI setSecret failed: {e}"))?;
            }
            Ok(())
        }

        fn delete_secret(&self, key: &str) -> anyhow::Result<()> {
            let k = key.to_string();
            let _ = self.jvm.attach_current_thread(|env| -> jni::errors::Result<()> {
                let jk = env.new_string(&k)?;
                env.call_static_method(
                    &self.bridge_cls,
                    jni_str!("deleteSecret"),
                    jni_sig!("(Ljava/lang/String;)V"),
                    &[JValue::Object(&jk)],
                )?;
                Ok(())
            });
            use ytm_core::vault::CredentialVault;
            let _ = ytm_core::vault::FileVault::new(self.data_dir.join("vault_fallback.bin"))
                .delete_secret(key);
            Ok(())
        }

        fn open_login_webview(&self, kind: LoginKind, auth_url: Option<&str>) {
            let kind_id: jint = match kind {
                LoginKind::YouTubeMusic => 0,
                LoginKind::Spotify => 1,
                LoginKind::LastFm => 2,
            };
            let url = auth_url.unwrap_or("https://music.youtube.com/").to_string();
            let _ = self.jvm.attach_current_thread(|env| -> jni::errors::Result<()> {
                let jurl = env.new_string(&url)?;
                env.call_static_method(
                    &self.bridge_cls,
                    jni_str!("openLoginWebView"),
                    jni_sig!("(ILjava/lang/String;)V"),
                    &[JValue::Int(kind_id), JValue::Object(&jurl)],
                )?;
                Ok(())
            });
        }

        fn poll_login_cookie(&self) -> Option<(LoginKind, String)> {
            queues().login_cookie.lock().take()
        }

        fn update_media_session(&self, meta: &MediaMetadataSnapshot) {
            let mut send_art_bytes: Option<Vec<u8>> = None;
            {
                let mut last = self.last_sent_art_vid.lock();
                if *last != meta.video_id
                    && let Some(ref raw_rgba) = meta.artwork_bytes
                    && !raw_rgba.is_empty()
                {
                    let len = raw_rgba.len() / 4;
                    let side = (len as f32).sqrt() as u32;
                    if (side * side * 4) as usize == raw_rgba.len()
                        && let Some(im) = image::RgbaImage::from_raw(side, side, raw_rgba.clone())
                    {
                        let mut png_out = Vec::new();
                        if image::DynamicImage::ImageRgba8(im)
                            .write_to(&mut std::io::Cursor::new(&mut png_out), image::ImageFormat::Png)
                            .is_ok()
                        {
                            send_art_bytes = Some(png_out);
                            *last = meta.video_id.clone();
                        }
                    }
                }
            }

            let title = meta.title.clone();
            let artist = meta.artist.clone();
            let album = meta.album.clone();
            let vid = meta.video_id.clone();
            let dur = meta.duration_ms as jlong;
            let pos = meta.position_ms as jlong;
            let playing = meta.playing as jboolean;

            let _ = self.jvm.attach_current_thread(|env| -> jni::errors::Result<()> {
                let jt = env.new_string(&title)?;
                let ja = env.new_string(&artist)?;
                let jal = env.new_string(&album)?;
                let jv = env.new_string(&vid)?;
                let jart: JByteArray = if let Some(ref bytes) = send_art_bytes {
                    env.byte_array_from_slice(bytes)?
                } else {
                    JByteArray::default()
                };
                env.call_static_method(
                    &self.bridge_cls,
                    jni_str!("updateMediaSession"),
                    jni_sig!("(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;JJZ[B)V"),
                    &[
                        JValue::Object(&jt),
                        JValue::Object(&ja),
                        JValue::Object(&jal),
                        JValue::Object(&jv),
                        JValue::Long(dur),
                        JValue::Long(pos),
                        JValue::Bool(playing),
                        JValue::Object(&jart),
                    ],
                )?;
                Ok(())
            });
        }

        fn poll_media_actions(&self) -> Vec<MediaAction> {
            let mut lock = queues().media_actions.lock();
            std::mem::take(&mut *lock)
        }

        fn system_insets(&self) -> EdgeInsets {
            *queues().insets.lock()
        }

        fn set_soft_keyboard(&self, visible: bool) {
            if visible {
                self.app.show_soft_input(true);
            } else {
                self.app.hide_soft_input(false);
            }
        }

        fn sync_soft_input_text(&self, text: &str, ime_search: bool) {
            let owned = text.to_string();
            let is_search = ime_search as jboolean;
            let _ = self.jvm.attach_current_thread(|env| -> jni::errors::Result<()> {
                let jt = env.new_string(&owned)?;
                env.call_static_method(
                    &self.bridge_cls,
                    jni_str!("syncSoftInputText"),
                    jni_sig!("(Ljava/lang/String;Z)V"),
                    &[JValue::Object(&jt), JValue::Bool(is_search)],
                )?;
                Ok(())
            });
        }

        fn poll_soft_input(&self) -> Option<SoftInputEvent> {
            queues().soft_input.lock().take()
        }

        fn set_keep_screen_on(&self, keep_on: bool) {
            let _ = self.jvm.attach_current_thread(|env| -> jni::errors::Result<()> {
                env.call_static_method(
                    &self.bridge_cls,
                    jni_str!("setKeepScreenOn"),
                    jni_sig!("(Z)V"),
                    &[JValue::Bool(keep_on)],
                )?;
                Ok(())
            });
        }

        fn set_app_icon_style(&self, style_id: &str) {
            let s = style_id.to_string();
            let _ = self.jvm.attach_current_thread(|env| -> jni::errors::Result<()> {
                let js = env.new_string(&s)?;
                env.call_static_method(
                    &self.bridge_cls,
                    jni_str!("setAppIconStyle"),
                    jni_sig!("(Ljava/lang/String;)V"),
                    &[JValue::Object(&js)],
                )?;
                Ok(())
            });
        }

        fn haptic_feedback(&self) {
            let _ = self.jvm.attach_current_thread(|env| -> jni::errors::Result<()> {
                env.call_static_method(
                    &self.bridge_cls,
                    jni_str!("hapticFeedback"),
                    jni_sig!("()V"),
                    &[],
                )?;
                Ok(())
            });
        }

        fn start_recognition_capture(&self) -> anyhow::Result<()> {
            queues().rec_pcm.lock().clear();
            let ok = self
                .jvm
                .attach_current_thread(|env| -> jni::errors::Result<bool> {
                    let v = env.call_static_method(
                        &self.bridge_cls,
                        jni_str!("startRecognitionCapture"),
                        jni_sig!("()Z"),
                        &[],
                    )?;
                    v.z()
                })
                .map_err(|e| anyhow!("JNI startRecognitionCapture: {e}"))?;
            if ok {
                Ok(())
            } else {
                Err(anyhow!("Audio capture permission denied or unavailable"))
            }
        }

        fn poll_recognition_pcm_16khz(&self) -> Option<Vec<f32>> {
            let mut q = queues().rec_pcm.lock();
            if q.is_empty() {
                None
            } else {
                Some(std::mem::take(&mut *q))
            }
        }

        fn stop_recognition_capture(&self) {
            let _ = self.jvm.attach_current_thread(|env| -> jni::errors::Result<()> {
                env.call_static_method(
                    &self.bridge_cls,
                    jni_str!("stopRecognitionCapture"),
                    jni_sig!("()V"),
                    &[],
                )?;
                Ok(())
            });
        }

        fn poll_back_pressed(&self) -> bool {
            queues().back_pressed.swap(false, Ordering::Relaxed)
        }

        fn share_url(&self, title: &str, url: &str) {
            let t = title.to_string();
            let u = url.to_string();
            let _ = self.jvm.attach_current_thread(|env| -> jni::errors::Result<()> {
                let jt = env.new_string(&t)?;
                let ju = env.new_string(&u)?;
                env.call_static_method(
                    &self.bridge_cls,
                    jni_str!("shareUrl"),
                    jni_sig!("(Ljava/lang/String;Ljava/lang/String;)V"),
                    &[JValue::Object(&jt), JValue::Object(&ju)],
                )?;
                Ok(())
            });
        }
    }

    fn load_bridge_class(
        jvm: &JavaVM,
        activity_ptr: *mut std::ffi::c_void,
    ) -> jni::errors::Result<Global<JClass<'static>>> {
        jvm.attach_current_thread(|env| -> jni::errors::Result<Global<JClass<'static>>> {
            let activity = unsafe { JObject::from_raw(env, activity_ptr as _) };
            let loader = env
                .call_method(&activity, jni_str!("getClassLoader"), jni_sig!("()Ljava/lang/ClassLoader;"), &[])?
                .l()?;
            let name = env.new_string("com.grapedjuice.ytmrs.AndroidBridge")?;
            let cls_obj = env
                .call_method(
                    &loader,
                    jni_str!("loadClass"),
                    jni_sig!("(Ljava/lang/String;)Ljava/lang/Class;"),
                    &[JValue::Object(&name)],
                )?
                .l()?;
            let cls: JClass = unsafe { JClass::from_raw(env, cls_obj.into_raw()) };
            env.call_static_method(
                &cls,
                jni_str!("setHostActivity"),
                jni_sig!("(Landroid/app/Activity;)V"),
                &[JValue::Object(&activity)],
            )?;
            let global = env.new_global_ref(&cls)?;
            // Prevent deleting the unowned activity handle
            std::mem::forget(activity);
            Ok(global)
        })
    }

    #[unsafe(no_mangle)]
    pub fn android_main(app: android_activity::AndroidApp) {
        android_logger::init_once(
            android_logger::Config::default()
                .with_max_level(log::LevelFilter::Info)
                .with_tag("ytm_rs"),
        );
        log::info!("Starting ytm-rs Android runtime");
        let _ = queues();

        let android_ctx = ndk_context::android_context();
        let jvm = Arc::new(unsafe { JavaVM::from_raw(android_ctx.vm().cast()) });
        let bridge_cls = load_bridge_class(&jvm, app.activity_as_ptr())
            .expect("load com.grapedjuice.ytmrs.AndroidBridge");

        let mut bridge = AndroidBridgeImpl {
            app: app.clone(),
            jvm: Arc::clone(&jvm),
            bridge_cls,
            data_dir: app
                .internal_data_path()
                .unwrap_or_else(|| PathBuf::from("/data/data/com.grapedjuice.ytmrs/files")),
            cache_dir: PathBuf::from("/data/data/com.grapedjuice.ytmrs/cache"),
            download_dir: app
                .external_data_path()
                .unwrap_or_else(|| PathBuf::from("/data/data/com.grapedjuice.ytmrs/files/downloads")),
            last_sent_art_vid: Mutex::new(String::new()),
        };

        if let Some(p) = bridge.call_string_getter(jni_str!("getDataDirPath")) {
            bridge.data_dir = PathBuf::from(p);
        }
        if let Some(p) = bridge.call_string_getter(jni_str!("getCacheDirPath")) {
            bridge.cache_dir = PathBuf::from(p);
        }
        if let Some(p) = bridge.call_string_getter(jni_str!("getDownloadDirPath")) {
            bridge.download_dir = PathBuf::from(p);
        }

        let bridge_arc: Arc<dyn PlatformBridge> = Arc::new(bridge);
        let run_res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            ytm_app::run_android(app, Arc::clone(&bridge_arc))
        }));
        bridge_arc.stop_recognition_capture();
        let exit_code = match run_res {
            Ok(Ok(())) => {
                log::info!("ytm-rs Android event loop exited cleanly");
                0
            }
            Ok(Err(e)) => {
                log::error!("eframe android exited with error: {e:?}");
                1
            }
            Err(_) => {
                log::error!("eframe android panicked");
                1
            }
        };
        drop(bridge_arc);
        // Bypass C++ __cxa_finalize on native thread to avoid ART CheckJNI DeleteGlobalRef aborts,
        // while terminating the process cleanly so winit's single-EventLoop guard starts fresh on next launch.
        unsafe extern "C" {
            fn _exit(status: std::ffi::c_int) -> !;
        }
        unsafe { _exit(exit_code) };
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_grapedjuice_ytmrs_AndroidBridge_nativeOnLoginCookie<'local>(
        mut unowned_env: EnvUnowned<'local>,
        _cls: JClass<'local>,
        kind: jint,
        cookie: JString<'local>,
    ) {
        unowned_env
            .with_env(|env| -> jni::errors::Result<()> {
                let s = cookie.try_to_string(env)?;
                let lk = match kind {
                    1 => LoginKind::Spotify,
                    2 => LoginKind::LastFm,
                    _ => LoginKind::YouTubeMusic,
                };
                *queues().login_cookie.lock() = Some((lk, s));
                Ok(())
            })
            .resolve::<LogErrorAndDefault>();
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_grapedjuice_ytmrs_AndroidBridge_nativeOnMediaAction<'local>(
        mut unowned_env: EnvUnowned<'local>,
        _cls: JClass<'local>,
        action_kind: jint,
        arg_long: jlong,
        arg_str: JString<'local>,
    ) {
        unowned_env
            .with_env(|env| -> jni::errors::Result<()> {
                let act = match action_kind {
                    0 => MediaAction::Play,
                    1 => MediaAction::Pause,
                    2 => MediaAction::Toggle,
                    3 => MediaAction::Next,
                    4 => MediaAction::Prev,
                    5 => MediaAction::SeekToMs(arg_long.max(0) as u64),
                    6 => MediaAction::Stop,
                    7 => MediaAction::SetVolume((arg_long as f32 / 1000.0).clamp(0.0, 1.0)),
                    8 => {
                        let s = arg_str.try_to_string(env)?;
                        MediaAction::DeepLink(s)
                    }
                    _ => return Ok(()),
                };
                queues().media_actions.lock().push(act);
                Ok(())
            })
            .resolve::<LogErrorAndDefault>();
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_grapedjuice_ytmrs_AndroidBridge_nativeOnInsetsChanged<'local>(
        _unowned_env: EnvUnowned<'local>,
        _cls: JClass<'local>,
        top: jfloat,
        bottom: jfloat,
        left: jfloat,
        right: jfloat,
        ime_bottom: jfloat,
    ) {
        *queues().insets.lock() = EdgeInsets {
            top,
            bottom,
            left,
            right,
            ime_bottom,
        };
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_grapedjuice_ytmrs_AndroidBridge_nativeOnBackPressed<'local>(
        _unowned_env: EnvUnowned<'local>,
        _cls: JClass<'local>,
    ) {
        queues().back_pressed.store(true, Ordering::Relaxed);
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_grapedjuice_ytmrs_AndroidBridge_nativeOnRecognitionPcm<'local>(
        mut unowned_env: EnvUnowned<'local>,
        _cls: JClass<'local>,
        samples: JFloatArray<'local>,
    ) {
        unowned_env
            .with_env(|env| -> jni::errors::Result<()> {
                let len = samples.len(env)?;
                if len > 0 {
                    let mut buf = vec![0.0f32; len];
                    samples.get_region(env, 0, &mut buf)?;
                    queues().rec_pcm.lock().extend_from_slice(&buf);
                }
                Ok(())
            })
            .resolve::<LogErrorAndDefault>();
    }

    fn utf16_offset_to_char_idx(text: &str, u16_off: i32) -> usize {
        if u16_off <= 0 {
            return 0;
        }
        let target = u16_off as usize;
        let mut units = 0usize;
        let mut chars = 0usize;
        for ch in text.chars() {
            if units >= target {
                break;
            }
            units += ch.len_utf16();
            chars += 1;
        }
        chars
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_grapedjuice_ytmrs_AndroidBridge_nativeOnSoftInputChanged<'local>(
        mut unowned_env: EnvUnowned<'local>,
        _cls: JClass<'local>,
        text: JString<'local>,
        sel_start: jint,
        sel_end: jint,
        dismissed: jboolean,
    ) {
        unowned_env
            .with_env(|env| -> jni::errors::Result<()> {
                let txt = text.try_to_string(env)?;
                let cs = utf16_offset_to_char_idx(&txt, sel_start);
                let ce = utf16_offset_to_char_idx(&txt, sel_end);
                let mut slot = queues().soft_input.lock();
                let prev_submit = slot.as_ref().map(|e| e.submit).unwrap_or(false);
                *slot = Some(SoftInputEvent {
                    text: Some(txt),
                    selection_start: cs,
                    selection_end: ce,
                    submit: prev_submit,
                    dismissed,
                });
                Ok(())
            })
            .resolve::<LogErrorAndDefault>();
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_grapedjuice_ytmrs_AndroidBridge_nativeOnEditorAction<'local>(
        _unowned_env: EnvUnowned<'local>,
        _cls: JClass<'local>,
        action: jint,
    ) {
        // IME_ACTION_SEARCH (3), IME_ACTION_DONE (6), IME_ACTION_GO (2), IME_ACTION_SEND (4), IME_ACTION_UNSPECIFIED (0)
        if action != 5 {
            let mut slot = queues().soft_input.lock();
            if let Some(ref mut ev) = *slot {
                ev.submit = true;
            } else {
                *slot = Some(SoftInputEvent {
                    submit: true,
                    ..Default::default()
                });
            }
        }
    }
}

#[cfg(not(target_os = "android"))]
pub fn android_crate_host_check() -> bool {
    ytm_core::core_ready() && {
        let _ = std::any::type_name::<ytm_app::bridge::DesktopBridge>();
        true
    }
}
