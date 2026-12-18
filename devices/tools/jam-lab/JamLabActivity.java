package com.ciacco.jamlab;

import android.app.Activity;
import android.os.Bundle;
import android.text.InputType;
import android.view.WindowManager;
import android.widget.*;
import java.util.Base64;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import org.json.JSONArray;
import org.json.JSONObject;

/** Experimental Android UI; only local device or Android emulator host. */
public final class JamLabActivity extends Activity {
    private final ExecutorService network = Executors.newSingleThreadExecutor();
    private LinearLayout panel;
    private LinearLayout offers;
    private TextView status;
    private Spinner endpoint;
    private EditText port;
    private EditText anchor;
    private EditText invitation;
    private Button join;
    private Button load;
    private GuestSession session;

    private static final class GuestSession {
        final String host, token;
        final int port;
        final byte[] anchor;
        GuestSession(String host, int port, byte[] anchor, String token) {
            this.host = host;
            this.port = port;
            this.anchor = anchor;
            this.token = token;
        }
    }

    @Override public void onCreate(Bundle saved) {
        super.onCreate(saved);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
        ScrollView scroll = new ScrollView(this);
        panel = new LinearLayout(this);
        panel.setOrientation(LinearLayout.VERTICAL);
        int pad = Math.round(20 * getResources().getDisplayMetrics().density);
        panel.setPadding(pad, pad, pad, pad);
        scroll.addView(panel);
        setContentView(scroll);
        TextView title = label("Ciacco · invitado de laboratorio");
        title.setTextSize(23);
        label("Únicamente localhost o emulador. No uses este prototipo en Wi‑Fi. Confía solo en el ancla que te entrega tu anfitrión de laboratorio.");
        label("Destino local");
        endpoint = new Spinner(this);
        endpoint.setAdapter(new ArrayAdapter<>(this, android.R.layout.simple_spinner_dropdown_item,
            new String[]{"127.0.0.1", "10.0.2.2"}));
        panel.addView(endpoint);
        port = field("Puerto de prueba", InputType.TYPE_CLASS_NUMBER);
        anchor = field("Ancla pública DER en Base64", InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);
        invitation = field("Código de un solo uso", InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_PASSWORD);
        join = button("Canjear invitación", this::connect);
        load = button("Actualizar ofertas", this::refresh);
        load.setEnabled(false);
        status = label("Esperando invitación");
        status.setAccessibilityLiveRegion(android.view.View.ACCESSIBILITY_LIVE_REGION_POLITE);
        offers = new LinearLayout(this);
        offers.setOrientation(LinearLayout.VERTICAL);
        panel.addView(offers);
    }

    private TextView label(String text) {
        TextView item = new TextView(this);
        item.setText(text);
        panel.addView(item);
        return item;
    }

    private EditText field(String hint, int type) {
        EditText field = new EditText(this);
        field.setHint(hint);
        field.setInputType(type);
        field.setSingleLine(true);
        field.setSaveEnabled(false);
        panel.addView(field);
        return field;
    }

    private Button button(String text, Runnable action) {
        Button button = new Button(this);
        button.setText(text);
        button.setOnClickListener(v -> action.run());
        panel.addView(button);
        return button;
    }

    private void connect() {
        final String host = (String)endpoint.getSelectedItem();
        final String code = invitation.getText().toString().trim();
        final int targetPort;
        final byte[] ca;
        try {
            targetPort = Integer.parseInt(port.getText().toString().trim());
            String encoded = anchor.getText().toString().trim();
            if (encoded.length() > 12000) throw new IllegalArgumentException();
            ca = Base64.getDecoder().decode(encoded);
        } catch (IllegalArgumentException bad) {
            status.setText("Revisa el puerto y el ancla pública.");
            return;
        }
        session = null;
        offers.removeAllViews();
        load.setEnabled(false);
        join.setEnabled(false);
        status.setText("Comprobando TLS y canjeando…");
        network.execute(() -> {
            try {
                JSONObject reply = new JSONObject(JamPinnedGuest.redeem(host, targetPort, ca, code));
                GuestSession granted = new GuestSession(host, targetPort, ca, reply.getString("token"));
                runOnUiThread(() -> {
                    if (isDestroyed()) return;
                    session = granted;
                    status.setText("Invitación aceptada.");
                    invitation.setText("");
                    anchor.setText("");
                    join.setEnabled(true);
                    load.setEnabled(true);
                    refresh();
                });
            } catch (Exception failed) {
                runOnUiThread(() -> {
                    if (isDestroyed()) return;
                    join.setEnabled(true);
                    status.setText("No se pudo verificar la sala o la invitación ya no es válida.");
                });
            }
        });
    }

    private void refresh() {
        GuestSession current = session;
        if (current == null) return;
        load.setEnabled(false);
        network.execute(() -> {
            try {
                JSONArray list = new JSONObject(JamPinnedGuest.shortlist(
                    current.host, current.port, current.anchor, current.token)).getJSONArray("offers");
                runOnUiThread(() -> {
                    if (isDestroyed() || session != current) return;
                    offers.removeAllViews();
                    status.setText(list.length() == 0 ? "Aún no hay ofertas." : "Pistas publicadas");
                    for (int i = 0; i < Math.min(32, list.length()); i++) {
                        JSONObject item = list.optJSONObject(i);
                        if (item == null) continue;
                        long id = item.optLong("id", 0);
                        if (id <= 0) continue;
                        Button offer = new Button(this);
                        offer.setText("Proponer: " + item.optString("title", "Pista") + " · " + item.optString("artist"));
                        offer.setOnClickListener(v -> propose(current, id));
                        offers.addView(offer);
                    }
                    load.setEnabled(true);
                });
            } catch (Exception failed) { reportFailure(current); }
        });
    }

    private void propose(GuestSession current, long offerId) {
        if (session != current) return;
        network.execute(() -> {
            try {
                JamPinnedGuest.propose(current.host, current.port, current.anchor, current.token, offerId);
                runOnUiThread(() -> {
                    if (!isDestroyed() && session == current)
                        status.setText("Propuesta enviada. El anfitrión decide si entra en la cola.");
                });
            } catch (Exception failed) { reportFailure(current); }
        });
    }

    private void reportFailure(GuestSession current) {
        runOnUiThread(() -> {
            if (isDestroyed() || session != current) return;
            load.setEnabled(true);
            status.setText("La sala no aceptó la solicitud. Comprueba que siga abierta.");
        });
    }

    @Override protected void onDestroy() {
        session = null;
        network.shutdownNow();
        super.onDestroy();
    }
}
