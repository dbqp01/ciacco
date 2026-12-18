package com.ciacco.jamlab;

// Standalone guest transport primitive for the local QA lab; not in the Android APK.
import java.io.*;
import java.net.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.security.*;
import java.security.cert.CertificateFactory;
import java.security.cert.X509Certificate;
import javax.net.ssl.*;

public final class JamPinnedGuest {
    private static final String LAB_IP = "127.0.0.1";
    private static final int MAX_BYTES = 65536;

    private static SSLSocketFactory isolatedTrust(byte[] publicAnchor) throws GeneralSecurityException, IOException {
        if (publicAnchor.length == 0 || publicAnchor.length > 8192) throw new IOException("Invalid QA trust anchor");
        X509Certificate ca = (X509Certificate)CertificateFactory.getInstance("X.509")
            .generateCertificate(new ByteArrayInputStream(publicAnchor));
        ca.checkValidity();
        if (ca.getBasicConstraints() < 0) throw new IOException("Expected a room CA");
        KeyStore roots = KeyStore.getInstance(KeyStore.getDefaultType());
        roots.load(null, null);
        roots.setCertificateEntry("ciacco-room", ca);
        TrustManagerFactory trust = TrustManagerFactory.getInstance(TrustManagerFactory.getDefaultAlgorithm());
        trust.init(roots);
        SSLContext tls = SSLContext.getInstance("TLSv1.3");
        tls.init(null, trust.getTrustManagers(), null);
        return tls.getSocketFactory();
    }

    // No browser trust override, no Android/system CA install, no credentials in URL.
    public static String shortlist(int port, byte[] publicAnchor, String token)
            throws IOException, GeneralSecurityException {
        return shortlist(LAB_IP, port, publicAnchor, token);
    }

    public static String shortlist(String host, int port, byte[] publicAnchor, String token)
            throws IOException, GeneralSecurityException {
        return exchange(host, port, publicAnchor, token, "shortlist", null);
    }

    public static String redeem(int port, byte[] publicAnchor, String code)
            throws IOException, GeneralSecurityException {
        return redeem(LAB_IP, port, publicAnchor, code);
    }

    public static String redeem(String host, int port, byte[] publicAnchor, String code)
            throws IOException, GeneralSecurityException {
        return exchange(host, port, publicAnchor, code, "redeem", "{\"code\":\"" + code + "\"}");
    }

    public static String propose(String host, int port, byte[] publicAnchor, String token, long offerId)
            throws IOException, GeneralSecurityException {
        if (offerId <= 0) throw new IOException("Invalid offer");
        return exchange(host, port, publicAnchor, token, "propose", "{\"id\":" + offerId + "}");
    }

    private static String exchange(String host, int port, byte[] publicAnchor, String secret,
                                   String route, String data) throws IOException, GeneralSecurityException {
        if (!(LAB_IP.equals(host) || "10.0.2.2".equals(host))
                || port < 1024 || port > 65535 || !secret.matches("[0-9a-f]{64}"))
            throw new IOException("Invalid QA endpoint or credential");
        URL endpoint = URI.create("https://" + host + ":" + port + "/v1/jam/guest/" + route).toURL();
        HttpsURLConnection conn = (HttpsURLConnection) endpoint.openConnection(Proxy.NO_PROXY);
        conn.setSSLSocketFactory(isolatedTrust(publicAnchor));
        // Deliberately leave the platform's hostname verification enabled.
        conn.setInstanceFollowRedirects(false);
        conn.setConnectTimeout(4000);
        conn.setReadTimeout(4000);
        if (!route.equals("redeem")) conn.setRequestProperty("Authorization", "Bearer " + secret);
        try {
            if (data != null) {
                byte[] body = data.getBytes(StandardCharsets.US_ASCII);
                conn.setRequestMethod("POST");
                conn.setRequestProperty("Content-Type", "application/json");
                conn.setFixedLengthStreamingMode(body.length);
                conn.setDoOutput(true);
                try (OutputStream stream = conn.getOutputStream()) {
                    stream.write(body);
                }
            }
            int status = conn.getResponseCode();
            if (status != 200) throw new IOException("Unexpected Jam response " + status);
            try (InputStream stream = conn.getInputStream(); ByteArrayOutputStream out = new ByteArrayOutputStream()) {
                byte[] block = new byte[2048];
                int found;
                while ((found = stream.read(block)) != -1) {
                    if (out.size() + found > MAX_BYTES) throw new IOException("Jam response too large");
                    out.write(block, 0, found);
                }
                return new String(out.toByteArray(), StandardCharsets.UTF_8);
            }
        } finally {
            conn.disconnect();
        }
    }

    // Test runner: token on stdin; public anchor only on disk.
    public static void main(String[] args) throws Exception {
        if (args.length != 3 || !(args[2].equals("redeem") || args[2].equals("shortlist")))
            throw new IllegalArgumentException("port, QA anchor and action required");
        int port = Integer.parseInt(args[0]);
        Path path = Path.of(args[1]);
        if (Files.size(path) > 8192) throw new IOException("QA anchor too large");
        String token = new BufferedReader(new InputStreamReader(System.in, StandardCharsets.US_ASCII)).readLine();
        if (token == null) throw new IOException("Missing guest credential");
        byte[] anchor = Files.readAllBytes(path);
        System.out.println(args[2].equals("redeem")
                ? redeem(port, anchor, token) : shortlist(port, anchor, token));
    }
}
