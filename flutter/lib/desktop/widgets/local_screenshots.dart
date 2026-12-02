import 'dart:convert';
import 'dart:io';

import 'package:flutter/material.dart';
import 'package:flutter_hbb/common.dart';
import 'package:flutter_hbb/models/model.dart';
import 'package:flutter_hbb/models/platform_model.dart';

/// Screenshots taken on this machine during this run, newest first. Tapping one
/// puts it back on this machine's clipboard.
Future<void> showLocalScreenshotsPanel(BuildContext context, FFI ffi) async {
  final raw = bind.sessionLocalScreenshots(sessionId: ffi.sessionId);
  var paths = <String>[];
  try {
    paths = (jsonDecode(raw) as List).cast<String>();
  } catch (e) {
    debugPrint('Failed to read the local screenshots: $e');
  }
  if (!context.mounted) return;
  await showDialog<void>(
    context: context,
    builder: (dialogContext) => AlertDialog(
      title: Text(translate('Screenshots taken here')),
      content: paths.isEmpty
          ? Text(translate('No screenshots yet'))
          : SizedBox(
              width: 560,
              height: 360,
              child: GridView.builder(
                gridDelegate: const SliverGridDelegateWithMaxCrossAxisExtent(
                  maxCrossAxisExtent: 180,
                  mainAxisSpacing: 8,
                  crossAxisSpacing: 8,
                ),
                itemCount: paths.length,
                itemBuilder: (_, index) => InkWell(
                  onTap: () {
                    final err = bind.sessionLocalScreenshotCopy(
                        sessionId: ffi.sessionId, path: paths[index]);
                    showToast(
                        err.isEmpty ? translate('Copied to clipboard') : err);
                  },
                  child: Image.file(
                    File(paths[index]),
                    fit: BoxFit.contain,
                    errorBuilder: (_, __, ___) => const Icon(Icons.broken_image),
                  ),
                ),
              ),
            ),
      actions: [
        TextButton(
          onPressed: () => Navigator.of(dialogContext).pop(),
          child: Text(translate('Close')),
        ),
      ],
    ),
  );
}
