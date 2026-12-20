package com.demarc.c64;

import android.content.Context;
import android.text.InputType;
import android.view.KeyEvent;
import android.view.View;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputMethodManager;

/** Opens the soft keyboard, and hands on what is typed on it. The view of a NativeActivity is no text field. */
class KeyboardView extends View {
    private static native void nativeChar(int c);

    private static native void nativeKey(int keyCode);

    KeyboardView(Context context) {
        super(context);
        setFocusable(true);
        setFocusableInTouchMode(true);
    }

    void show(boolean show) {
        InputMethodManager imm = getContext().getSystemService(InputMethodManager.class);
        if (show) {
            requestFocus();
            // Not laid out yet the first time, and so not served.
            post(() -> imm.showSoftInput(this, 0));
        } else {
            imm.hideSoftInputFromWindow(getWindowToken(), 0);
            clearFocus();
        }
    }

    @Override
    public boolean onCheckIsTextEditor() {
        return true;
    }

    @Override
    public InputConnection onCreateInputConnection(EditorInfo info) {
        // As a password, each letter comes at once.
        info.inputType = InputType.TYPE_CLASS_TEXT
                | InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD
                | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS;
        info.imeOptions = EditorInfo.IME_ACTION_DONE | EditorInfo.IME_FLAG_NO_FULLSCREEN;
        return new Typing();
    }

    /** Straight to the native side: the window drops keys while the keyboard has the focus. */
    private class Typing extends BaseInputConnection {
        /** What is still being composed, and was typed already. */
        private String composing = "";

        Typing() {
            super(KeyboardView.this, false);
        }

        /** Type `text` in place of what is being composed. */
        private void type(String text) {
            int same = 0;
            while (same < text.length() && same < composing.length()
                    && text.charAt(same) == composing.charAt(same)) {
                same++;
            }
            for (int i = same; i < composing.length(); i++) {
                nativeKey(KeyEvent.KEYCODE_DEL);
            }
            text.substring(same).codePoints().forEach(KeyboardView::nativeChar);
        }

        @Override
        public boolean setComposingText(CharSequence text, int cursor) {
            type(text.toString());
            composing = text.toString();
            return true;
        }

        @Override
        public boolean commitText(CharSequence text, int cursor) {
            type(text.toString());
            composing = "";
            return true;
        }

        @Override
        public boolean finishComposingText() {
            composing = "";
            return true;
        }

        @Override
        public boolean deleteSurroundingText(int before, int after) {
            for (int i = 0; i < before; i++) {
                nativeKey(KeyEvent.KEYCODE_DEL);
            }
            return true;
        }

        @Override
        public boolean deleteSurroundingTextInCodePoints(int before, int after) {
            return deleteSurroundingText(before, after);
        }

        @Override
        public boolean sendKeyEvent(KeyEvent event) {
            if (event.getAction() == KeyEvent.ACTION_DOWN) {
                int c = event.getUnicodeChar();
                if (c >= ' ') {
                    nativeChar(c);
                } else {
                    nativeKey(event.getKeyCode());
                }
            }
            return true;
        }

        @Override
        public boolean performEditorAction(int action) {
            nativeKey(KeyEvent.KEYCODE_ENTER);
            return true;
        }
    }
}
