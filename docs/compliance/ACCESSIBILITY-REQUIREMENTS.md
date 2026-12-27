<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Accessibility Requirements

**Status:** adopted product and engineering baseline. This document does not claim that the current desktop or applications conform to the EAA or any harmonised standard.

## 1. Product requirement

Accessibility is part of functional correctness from architecture through release. Evaluate the European Accessibility Act (Directive (EU) 2019/882), its applicable product category, Annex I requirements, relevant harmonised standards and the national law implementing it before making a conformity claim.

## 2. Semantic accessibility

Every interactive control and meaningful content element must expose appropriate:
- role and accessible name;
- value, state and description;
- relationships, grouping and reading order;
- keyboard actions and focus behavior;
- change notifications to assistive technologies.

Do not rely on visual appearance or widget type alone to convey semantics. Dynamic content, menus, dialogs, notifications and errors must be announced appropriately.

## 3. Keyboard and alternative operation

- All core workflows must be operable without a pointer.
- Provide logical tab order, visible focus, predictable focus restoration and documented shortcuts.
- No drag-only operation; provide keyboard or direct alternative for move, resize, reorder and selection.
- Do not trap focus except in a correctly managed modal interaction.
- Ensure shortcuts do not conflict unpredictably with input methods or assistive technology.

## 4. Visual presentation

Support text/UI scaling without clipping or loss of function, sufficient contrast, high-contrast preferences, clear focus indicators and non-color status cues. Do not encode meaning only through color, shape or position. Respect reduced-motion and transparency preferences. Avoid flashing and unnecessary animation. Text must remain readable across supported display densities and scaling levels.

## 5. Audio, captions and sensory alternatives

Provide captions or text alternatives for relevant audio content and meaningful visual alternatives for audio-only status where applicable. System alerts must have visual and accessible semantic equivalents. Do not require hearing, color perception, fine motor precision or a single sensory channel to complete essential tasks.

## 6. Assistive technology interoperability

Plan for established Linux accessibility infrastructure and interoperability rather than a private incompatible stack. Preserve accessible object semantics through toolkit, Shell, compositor and application boundaries. Screen readers, magnification, on-screen keyboard, switch input, Braille and speech interfaces must be considered in the platform architecture according to product scope and feasibility.

## 7. Documents, help and onboarding

User-facing documentation, installation, first-run flows, recovery instructions, update notices and support channels must be accessible. Provide clear language, structured headings, meaningful link text and non-visual equivalents for diagrams or visual instructions.

## 8. Testing and evidence

Accessibility verification must include:
- keyboard-only completion of critical workflows;
- screen-reader/assistive-technology inspection;
- semantic tree and focus-order review;
- scaling, contrast and reduced-motion checks;
- error, permission, timeout and notification flows;
- representative first-party applications and settings;
- documented limitations and supported configurations.

Automated checks can help but cannot replace assistive-technology and human evaluation. Record hardware, software, toolkit, versions, workflow and results. Do not state EAA conformity based only on a checklist or one screen-reader demonstration.

## 9. Component ownership

- Shared UI toolkit owns control semantics and reusable accessible behavior.
- Shell owns desktop-level navigation, focus integration and system surfaces.
- Applications own content semantics and task workflows.
- Platform accessibility services/adapters own interoperability with assistive technology.
- The service owning a capability must expose its state and errors in an accessible form.

No layer may assume another layer will repair missing semantics later.
