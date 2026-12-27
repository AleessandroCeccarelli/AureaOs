<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# EU Regulatory Matrix for AureaOS

**Status:** initial legal-applicability screening, adopted as a maintenance document. It is not legal advice or a formal classification.

## 1. Known product context and assumptions to validate

The repository describes AureaOS as an independently branded Fedora-derived Linux distribution with a first-party desktop, system services and applications. Whether a specific EU obligation applies depends on facts not established by source code alone: who places the product on the market, whether distribution is commercial or non-commercial, the relevant legal entity and its size, whether the product is supplied for payment or as part of a service, the release/distribution date, and which online or cloud services are operated.

Do not infer exemption or applicability solely from an open-source license. Reassess when the distribution, funding, commercial model, legal entity or service offering changes.

## 2. Screening matrix

| Instrument | Potential AureaOS relevance | Key dates / trigger | Engineering response |
|---|---|---|---|
| Regulation (EU) 2024/2847 — Cyber Resilience Act (CRA) | Software products with digital elements placed on the EU market; manufacturer, importer, distributor and open-source steward roles differ. | Main application from 11 December 2027. Article 14 vulnerability/incident reporting applies from 11 September 2026. Specific open-source steward provisions have their own applicability date. | Establish product/component inventory, vulnerability handling, secure-by-design lifecycle, support period, update capability, SBOM/provenance and role assessment. Do not assume every community contributor is a manufacturer or steward. |
| Regulation (EU) 2016/679 — GDPR | Applies where personal data is processed in the context of an EU establishment or other territorial scope. Relevant to accounts, diagnostics, telemetry, identifiers, cloud/AI integrations, support and synchronization. | Applicable since 25 May 2018; applicability depends on processing and territorial scope. | Map data and purposes, identify controller/processor roles and lawful bases, minimize data, set retention, support rights and assess DPIA need for high-risk processing. |
| Directive (EU) 2019/882 — European Accessibility Act (EAA) | Covers specified products/services, including relevant consumer general-purpose computer hardware systems and operating systems; classification and exemptions must be assessed. | Applies from 28 June 2025, subject to scope, transitional provisions and national implementation. | Design for accessible operation, information, UI and documentation; verify applicable Annex I requirements and national law for the actual product category. |
| Directive (EU) 2024/2853 — revised Product Liability Directive | Expressly includes software in product scope; free/open-source software developed or supplied outside a commercial activity is treated differently under the Directive's exclusion. | Member States must transpose by 9 December 2026; new rules apply to products placed on the market or put into service after 9 December 2026. | Preserve version/provenance, release records, known-defect and security-fix history, support policy and evidence of product safety decisions. Determine commercial activity and national transposition before relying on an exclusion. |
| Directive (EU) 2022/2555 — NIS2 | May apply to an entity in a listed sector/type and size threshold, or under special designation; not automatically to every OS project. | National transposition deadline was 17 October 2024; actual obligations depend on national implementation and entity classification. | Screen legal entity, sector, size, services and national competent authority. If in scope, establish risk management, incident handling, continuity, supply-chain and reporting processes. |
| Regulation (EU) 2023/988 — General Product Safety Regulation (GPSR) | May be relevant to consumer products where its scope and relationship with sector-specific EU harmonisation legislation make it applicable; software-only distribution needs careful classification. | Applicable from 13 December 2024, subject to scope and exclusions. | Include in product classification review if AureaOS is supplied as a consumer product or bundled with hardware/services. Do not assume it applies to every software download. |
| Regulation (EU) 2022/2554 — DORA | Usually relevant to financial entities and specified ICT third-party providers under its scope, not an ordinary desktop OS by default. | Applicable from 17 January 2025. | Reassess only if AureaOS or its operator supplies an in-scope ICT service/provider or enters relevant financial-sector arrangements. |

## 3. Official primary sources

The following are primary legal texts or official EU guidance. The consolidated text and national implementing law should be checked at the time of each legal decision.

- CRA, Regulation (EU) 2024/2847: https://eur-lex.europa.eu/eli/reg/2024/2847/oj
- European Commission CRA overview and implementation information: https://digital-strategy.ec.europa.eu/en/policies/cyber-resilience-act
- GDPR, Regulation (EU) 2016/679: https://eur-lex.europa.eu/eli/reg/2016/679/oj
- EAA, Directive (EU) 2019/882: https://eur-lex.europa.eu/eli/dir/2019/882/oj
- Commission EAA overview: https://ec.europa.eu/social/main.jsp?catId=1202
- Revised Product Liability Directive, Directive (EU) 2024/2853: https://eur-lex.europa.eu/eli/dir/2024/2853/oj
- NIS2, Directive (EU) 2022/2555: https://eur-lex.europa.eu/eli/dir/2022/2555/oj
- GPSR, Regulation (EU) 2023/988: https://eur-lex.europa.eu/eli/reg/2023/988/oj
- DORA, Regulation (EU) 2022/2554: https://eur-lex.europa.eu/eli/reg/2022/2554/oj

## 4. Decision rules

1. This matrix is a screening tool, not a declaration that all instruments apply.
2. For each release model, identify the legal entity and role: manufacturer, importer, distributor, open-source software steward, controller, processor, essential/important entity, service provider or other relevant classification.
3. Document the factual basis for each applicability conclusion, including jurisdiction, distribution channel, commercial activity, size and service scope.
4. Where classification is uncertain, keep the issue open and obtain qualified legal review before relying on an exemption or making a market-compliance claim.
5. Revisit this matrix when product scope, distribution, commercial activity, cloud services, telemetry, legal entity, EU law or national implementation changes.

## 5. Current conclusion

AureaOS should be engineered to meet strong CRA-style cybersecurity, GDPR privacy and EAA accessibility expectations regardless of the final applicability analysis. This is a prudent product baseline, not a statement that the project has completed a legal conformity assessment.
