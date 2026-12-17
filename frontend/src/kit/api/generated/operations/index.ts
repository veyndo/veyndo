/** Generated native operation input contracts; do not edit. */
/** The registry determines operation names, requests and declared results. */
import type { Inputs0 } from "./inputs-0";
import type { Inputs1 } from "./inputs-1";
import type { Inputs2 } from "./inputs-2";
import type { Inputs3 } from "./inputs-3";
import type { Inputs4 } from "./inputs-4";
import type { Inputs5 } from "./inputs-5";
import type { Inputs6 } from "./inputs-6";
import type { Inputs7 } from "./inputs-7";
import type { Inputs8 } from "./inputs-8";
import type { Inputs9 } from "./inputs-9";
import type { Inputs10 } from "./inputs-10";
import type { Inputs11 } from "./inputs-11";
import type { Inputs12 } from "./inputs-12";
import type { Inputs13 } from "./inputs-13";
import type { Inputs14 } from "./inputs-14";
import type { Inputs15 } from "./inputs-15";
import type { Inputs16 } from "./inputs-16";
import type { Inputs17 } from "./inputs-17";
import type { Inputs18 } from "./inputs-18";
export type OperationInputs = Inputs0 &
  Inputs1 &
  Inputs2 &
  Inputs3 &
  Inputs4 &
  Inputs5 &
  Inputs6 &
  Inputs7 &
  Inputs8 &
  Inputs9 &
  Inputs10 &
  Inputs11 &
  Inputs12 &
  Inputs13 &
  Inputs14 &
  Inputs15 &
  Inputs16 &
  Inputs17 &
  Inputs18;
export type OperationName = keyof OperationInputs;
export type OperationCall<N extends OperationName> = {
  name: N;
  arguments: OperationInputs[N];
};
import type { JsonValue } from "./value";
export interface OperationOutputs {
  "checkout.select": {
    id: string;
    lineItems: Array<
      {
        id: string;
        price: {
          currency?: string;
          currencyScale?: number;
          totalMinor?: string;
          totalPrice: number;
          unitPrice?: number;
        } & Record<string, JsonValue>;
        quantity: number;
      } & Record<string, JsonValue>
    >;
    price: {
      currency?: string;
      currencyScale?: number;
      totalMinor?: string;
      totalPrice: number;
      unitPrice?: number;
    } & Record<string, JsonValue>;
    revision: number;
    selectionNeedsConfirmation?: boolean;
    status: string;
  } & Record<string, JsonValue>;
  "cart.create": {
    id: string;
    lineItems: Array<
      {
        id: string;
        price: {
          currency?: string;
          currencyScale?: number;
          totalMinor?: string;
          totalPrice: number;
          unitPrice?: number;
        } & Record<string, JsonValue>;
        quantity: number;
      } & Record<string, JsonValue>
    >;
    price: {
      currency?: string;
      currencyScale?: number;
      totalMinor?: string;
      totalPrice: number;
      unitPrice?: number;
    } & Record<string, JsonValue>;
    revision: number;
    selectionNeedsConfirmation?: boolean;
    status: string;
  } & Record<string, JsonValue>;
  "cart.replace": {
    id: string;
    lineItems: Array<
      {
        id: string;
        price: {
          currency?: string;
          currencyScale?: number;
          totalMinor?: string;
          totalPrice: number;
          unitPrice?: number;
        } & Record<string, JsonValue>;
        quantity: number;
      } & Record<string, JsonValue>
    >;
    price: {
      currency?: string;
      currencyScale?: number;
      totalMinor?: string;
      totalPrice: number;
      unitPrice?: number;
    } & Record<string, JsonValue>;
    revision: number;
    selectionNeedsConfirmation?: boolean;
    status: string;
  } & Record<string, JsonValue>;
  "cart.quote": {
    id: string;
    lineItems: Array<
      {
        id: string;
        price: {
          currency?: string;
          currencyScale?: number;
          totalMinor?: string;
          totalPrice: number;
          unitPrice?: number;
        } & Record<string, JsonValue>;
        quantity: number;
      } & Record<string, JsonValue>
    >;
    price: {
      currency?: string;
      currencyScale?: number;
      totalMinor?: string;
      totalPrice: number;
      unitPrice?: number;
    } & Record<string, JsonValue>;
    revision: number;
    selectionNeedsConfirmation?: boolean;
    status: string;
  } & Record<string, JsonValue>;
  "checkout.complete": {
    approvalId?: string;
    approvalRequired?: boolean;
    cart?: JsonValue;
    id?: string;
    obligations?: Array<JsonValue>;
    orderNumber?: string;
    payment?: JsonValue;
    state?: string;
    status?: string;
  } & Record<string, JsonValue>;
  "automation.validate_flow": { revision: number; saved: false; valid: true };
  "merchant.project.resolve": {
    currentAdmission: { admitted: Array<string>; denied: Array<string> };
    installationPerformed: false;
    resolution: {
      added: {
        approvalRequired: Array<string>;
        eventContracts: Array<string>;
        migrationFiles: Array<string>;
        modules: Array<string>;
        operations: Array<string>;
        packageMigrations: Array<string>;
        packagePermissions: Array<string>;
        permissionRequirements: Array<string>;
        routes: Array<string>;
        studio: Array<string>;
        surfaces: Array<string>;
        tables: Array<string>;
      };
      changedProviders: Array<string>;
      lock: {
        format: 1;
        order: Array<string>;
        providers: Record<
          string,
          {
            bound: Record<
              string,
              "required" | "optional" | "host" | "projection"
            >;
            capability: string;
            contractHash: string;
            package?: {
              contractDigest: string | null;
              digest: string;
              permissions: Array<string>;
              ports: Record<
                string,
                {
                  action: string;
                  provider: string;
                  schemaHash: string;
                  version: string;
                }
              >;
            };
            sourceHash: string;
            version: string;
          }
        >;
        roots: Array<string>;
        selected: {
          approvalRequired: Array<string>;
          eventContracts: Array<string>;
          migrationFiles: Array<string>;
          modules: Array<string>;
          operations: Array<string>;
          packageMigrations: Array<string>;
          packagePermissions: Array<string>;
          permissionRequirements: Array<string>;
          routes: Array<string>;
          studio: Array<string>;
          surfaces: Array<string>;
          tables: Array<string>;
        };
        source:
          "compiled-native-catalog" | "compiled-native-and-active-packages";
      };
      lockSha256: string;
      missingOutputSchemas: Array<string>;
      missingPrerequisites: Record<string, Array<string>>;
      mode: "workspace-preview-only";
      removed: {
        approvalRequired: Array<string>;
        eventContracts: Array<string>;
        migrationFiles: Array<string>;
        modules: Array<string>;
        operations: Array<string>;
        packageMigrations: Array<string>;
        packagePermissions: Array<string>;
        permissionRequirements: Array<string>;
        routes: Array<string>;
        studio: Array<string>;
        surfaces: Array<string>;
        tables: Array<string>;
      };
    };
    runtimeReadiness: {
      activePackages: Array<string>;
      externalChecksRequired: Array<string>;
      providerHealth: "notProbed";
      registeredNative: Array<string>;
    };
  };
  "merchant.operations.list": {
    flowActions: Array<
      {
        admitted: boolean;
        cost: string;
        facts: {
          audience: "shopper" | "merchant";
          conditions: Array<string>;
          effects: Array<string>;
          permissions: Array<string>;
          requires: Array<string>;
          risk: "low" | "medium" | "high";
          writes: boolean;
        } & Record<string, JsonValue>;
        name: string;
        requiresApproval: boolean;
      } & Record<string, JsonValue>
    >;
    operations: Array<
      {
        admitted: boolean;
        cost: string;
        facts: {
          audience: "shopper" | "merchant";
          conditions: Array<string>;
          effects: Array<string>;
          permissions: Array<string>;
          requires: Array<string>;
          risk: "low" | "medium" | "high";
          writes: boolean;
        } & Record<string, JsonValue>;
        name: string;
        readOnly: boolean;
        requiresApproval: boolean;
        ucp: Array<string>;
      } & Record<string, JsonValue>
    >;
    ucpCapabilities: Array<
      {
        id: string;
        operations: Array<string>;
        requiresApproval: boolean;
        version: string;
      } & Record<string, JsonValue>
    >;
    version: 1;
  };
  "merchant.operations.check": {
    approvalRequired: boolean;
    executable: boolean;
    steps: Array<{
      argumentError?: string;
      compensation?: string;
      index: number;
      name: string;
      reasons: Array<string>;
      unmetRequires: Array<string>;
      verdict: "allowed" | "approval" | "blocked" | "unknown";
    }>;
  };
}
